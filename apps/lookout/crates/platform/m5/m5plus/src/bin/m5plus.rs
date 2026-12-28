use std::time::{Duration, Instant};

use crux_core::Core;
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use esp_idf_svc::hal::{
    adc::oneshot::{AdcChannelDriver, AdcDriver},
    delay::{Ets, FreeRtos},
    gpio::{AnyIOPin, PinDriver, Pull},
    peripherals::Peripherals,
    spi::{SpiDeviceDriver, config::Config, config::DriverConfig},
    uart::UartRxDriver,
    units::FromValueType,
};
use m5_core::kiosk::{Cue, Kiosk, Showing};
use m5_core::pulse::Pulse;
use m5_core::{Device, ViewModel};
use mipidsi::{
    Builder,
    interface::SpiInterface,
    models::ST7789,
    options::{ColorInversion, Orientation, Rotation},
};
use platform_core::{Effect, Event, Lookout};

use m5plus::{battery, button, gnss, gnss::Gnss, panel, panel::Panel};

const DISPLAY_BUFFER: usize = 512;

const BATTERY_INTERVAL_S: u64 = 1;

const REPORT_INTERVAL_S: u64 = 60;

const REST_MS: u32 = 10;

const FRAME_MS: u32 = 20;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    let peripherals = Peripherals::take()?;

    let mut hold = PinDriver::output(peripherals.pins.gpio4)?;
    hold.set_high()?;

    let spi = SpiDeviceDriver::new_single(
        peripherals.spi2,
        peripherals.pins.gpio13,
        peripherals.pins.gpio15,
        Option::<AnyIOPin>::None,
        Some(peripherals.pins.gpio5),
        &DriverConfig::new(),
        &Config::new().baudrate(panel::SPI_MEGAHERTZ.MHz().into()),
    )?;
    let dc = PinDriver::output(peripherals.pins.gpio14)?;
    let rst = PinDriver::output(peripherals.pins.gpio12)?;

    let mut interface_buffer = [0u8; DISPLAY_BUFFER];
    let interface = SpiInterface::new(spi, dc, &mut interface_buffer);
    let display = Builder::new(ST7789, interface)
        .reset_pin(rst)
        .display_size(panel::WIDTH, panel::HEIGHT)
        .display_offset(panel::OFFSET_X, panel::OFFSET_Y)
        .invert_colors(ColorInversion::Inverted)
        .orientation(Orientation::new().rotate(Rotation::Deg0))
        .init(&mut Ets)
        .map_err(|err| format!("the display did not initialise: {err:?}"))?;
    let mut panel: Panel<_> = Panel::new(display);
    panel
        .clear()
        .map_err(|err| format!("the display did not clear: {err:?}"))?;

    let mut backlight = PinDriver::output(peripherals.pins.gpio27)?;
    backlight.set_high()?;

    let config = gnss::config();
    let candidates = [
        (
            UartRxDriver::new(
                peripherals.uart2,
                peripherals.pins.gpio33,
                Option::<AnyIOPin>::None,
                Option::<AnyIOPin>::None,
                &config,
            )?,
            33,
        ),
        (
            UartRxDriver::new(
                peripherals.uart1,
                peripherals.pins.gpio32,
                Option::<AnyIOPin>::None,
                Option::<AnyIOPin>::None,
                &config,
            )?,
            32,
        ),
    ];
    let Some(mut gnss) = Gnss::listening(
        candidates
            .into_iter()
            .map(|(uart, pin)| Gnss::new(uart, pin)),
    ) else {
        return Err("no NMEA on either Grove pin — check the unit is seated and powered".into());
    };
    log::info!("GNSS on G{} at {} baud", gnss.pin(), gnss::BAUDRATE);

    let adc = AdcDriver::new(peripherals.adc1)?;
    let mut battery_pin = AdcChannelDriver::new(&adc, peripherals.pins.gpio38, &battery::config())?;

    let presses = button::watch(PinDriver::input(peripherals.pins.gpio37, Pull::Floating)?)?;
    let mut pressed: u32 = 0;

    let core: Box<Core<Lookout<Device>>> = Box::new(Core::new());
    let replays = m5_core::carried::replays();
    let mut kiosk = m5_core::carried::kiosk();
    log::info!(
        "carrying {} crossings and {} replays of {} fixes; {} bytes of main task stack never used",
        m5_core::carried::crossings().len(),
        replays.len(),
        replays.iter().map(|journey| journey.len()).sum::<usize>(),
        stack_unused(),
    );

    let mut battery_read = Instant::now();
    let mut reported = Instant::now();
    let mut longest_sentence = Duration::ZERO;
    let mut longest_fix = Duration::ZERO;
    let mut slowest_fix = Duration::ZERO;
    let mut listened = Instant::now();
    let mut drawn = 0;
    let mut undrawn = 0;
    let mut least_main_unused = stack_unused();
    let mut least_button_unused = u32::MAX;

    loop {
        let mut effects = Vec::new();
        let now = Instant::now();

        for _ in presses.try_iter() {
            pressed += 1;
            match kiosk.as_mut() {
                Some(kiosk) => {
                    let was = kiosk.showing();
                    let is = kiosk.advance(now);
                    log::info!(
                        "the front button was pressed, {pressed} times since startup; \
                         the kiosk moves from {} to {}",
                        shown(was, replays.len()),
                        shown(is, replays.len()),
                    );
                }
                None => log::info!(
                    "the front button was pressed, {pressed} times since startup; \
                     the map carries no replays to show"
                ),
            }
        }

        if let Some(kiosk) = kiosk.as_mut() {
            match kiosk.due(now) {
                Some(Cue::Reset) => {
                    effects.extend(core.process_event(Event::Reset));
                    log::info!(
                        "the kiosk reset the core to show {}; {} bytes of main task stack never used",
                        shown(kiosk.showing(), replays.len()),
                        stack_unused(),
                    );
                }
                Some(Cue::Replay(replayed)) => match m5_core::carried::replayed(replayed) {
                    Ok(sample) => {
                        let started = Instant::now();
                        effects.extend(core.process_event(Event::Position(sample)));
                        let took = started.elapsed();
                        longest_fix = longest_fix.max(took);
                        if took > slowest_fix {
                            slowest_fix = took;
                            log::info!(
                                "the slowest replayed fix since startup rose to {} µs",
                                took.as_micros()
                            );
                        }
                    }
                    Err(unreplayed) => log::error!("could not replay {replayed:?}: {unreplayed}"),
                },
                None => {}
            }
        }

        let sentences = gnss.sentences();
        let live = kiosk
            .as_ref()
            .is_none_or(|kiosk| kiosk.showing() == Showing::Live);
        if live {
            for sentence in sentences {
                let started = Instant::now();
                effects.extend(core.process_event(Event::Sentence(sentence)));
                longest_sentence = longest_sentence.max(started.elapsed());
            }
        }

        if battery_read.elapsed().as_secs() >= BATTERY_INTERVAL_S {
            battery_read = Instant::now();
            match battery_pin.read() {
                Ok(at_pin) => {
                    let millivolts = battery::terminal_millivolts(at_pin);
                    if reported.elapsed().as_secs() >= REPORT_INTERVAL_S {
                        reported = Instant::now();
                        log::info!(
                            "battery {millivolts}mV ({at_pin}mV at the pin); \
                             {} bytes of main task stack never used, {} bytes of free heap; \
                             {} µs for the slowest sentence, which is the one that scanned, \
                             and {} µs for the slowest replayed fix",
                            stack_unused(),
                            free_heap(),
                            longest_sentence.as_micros(),
                            longest_fix.as_micros(),
                        );
                        longest_sentence = Duration::ZERO;
                        longest_fix = Duration::ZERO;
                    }
                    effects.extend(core.process_event(Event::Battery(millivolts)));
                }
                Err(unread) => log::warn!("battery read failed: {unread}"),
            }
        }

        if listened.elapsed().as_secs() >= REPORT_INTERVAL_S {
            listened = Instant::now();
            let heard = gnss.heard();
            log::info!(
                "GNSS sent {} bytes in the last {REPORT_INTERVAL_S}s: {} sentences, \
                 {} lines dropped as malformed, {} reads failed",
                heard.bytes,
                heard.sentences,
                heard.dropped,
                heard.failed_reads,
            );
            for sentence in heard.latest.values() {
                log::info!("latest {sentence}");
            }
            let view = core.view();
            log::info!(
                "the core holds {} {}, quality {}; the panel drew {drawn} times and failed {undrawn}",
                view.latitude,
                view.longitude,
                view.quality,
            );
            drawn = 0;
            undrawn = 0;
        }

        for effect in effects {
            match effect {
                Effect::Render(_) => match panel.show(shown_view(core.view(), kiosk.as_ref())) {
                    Ok(()) => drawn += 1,
                    Err(err) => {
                        undrawn += 1;
                        log::error!("could not draw the panel: {err:?}");
                    }
                },
                Effect::Crossings(_) => {
                    core.process_event(Event::Crossings(Vec::new()));
                }
                Effect::Notify(request) => {
                    if let Some(pulse) =
                        Pulse::noticed(&request.operation.0, Instant::now(), panel::HEIGHT)
                    {
                        log::info!(
                            "a notice that a crossing was {:?} sweeps a pulse",
                            pulse.kind()
                        );
                        if let Err(err) = sweep(&mut panel, pulse) {
                            log::error!("could not draw the pulse: {err:?}");
                        }
                    }
                }
                Effect::Lines(_) | Effect::Water(_) => {}
            }
        }

        let main_unused = stack_unused();
        if main_unused < least_main_unused {
            least_main_unused = main_unused;
            log::info!("the main task's unused stack fell to {main_unused} bytes");
        }
        if let Some(button_unused) = button::stack_unused() {
            if button_unused < least_button_unused {
                least_button_unused = button_unused;
                log::info!("the button task's unused stack fell to {button_unused} bytes");
            }
        }

        FreeRtos::delay_ms(REST_MS);
    }
}

fn sweep<D: DrawTarget<Color = Rgb565>>(
    panel: &mut Panel<D>,
    mut pulse: Pulse,
) -> Result<(), D::Error> {
    while let Some(frame) = pulse.frame(Instant::now()) {
        panel.pulse(&frame, pulse.kind())?;
        FreeRtos::delay_ms(FRAME_MS);
    }
    Ok(())
}

fn shown_view(view: ViewModel, kiosk: Option<&Kiosk>) -> ViewModel {
    match kiosk.and_then(Kiosk::label) {
        Some(label) => ViewModel {
            quality: label,
            ..view
        },
        None => view,
    }
}

fn shown(showing: Showing, journeys: usize) -> String {
    match showing {
        Showing::Live => "live data".to_string(),
        Showing::Replay(journey) => format!("replay {} of {journeys}", journey + 1),
    }
}

fn stack_unused() -> u32 {
    // Safe: a null task handle means the calling task, and this reads FreeRTOS's own
    // bookkeeping without touching it.
    unsafe { esp_idf_svc::sys::uxTaskGetStackHighWaterMark(std::ptr::null_mut()) }
}

fn free_heap() -> u32 {
    // Safe: it reads the allocator's own accounting.
    unsafe { esp_idf_svc::sys::esp_get_free_heap_size() }
}

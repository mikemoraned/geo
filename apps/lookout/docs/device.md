# The device

What the M5StickC PLUS2 and its GPS/BDS Unit do, established by running code on them. Check
here before assuming anything about the hardware: several entries contradict what the vendor
or the community documentation says.

## The board

ESP32-PICO-V3-02, chip revision v3.1, 8 MB flash, 160 MHz, 2 MB PSRAM, ESP-IDF v5.5.3.

There is no AXP192 on the PLUS2, so power-management code written for the StickC *Plus* does
not apply, and there is no PMIC to ask for a battery voltage.

- **G4 (HOLD) must be driven high to stay alive on battery.** Set it before anything else
  and keep the `PinDriver` alive for the life of the program: dropping it resets the pin and
  cuts power. On USB the board runs either way, which is how this is missed.
- **PSRAM needs no PICO-specific pin overrides.** Stock `CONFIG_SPIRAM=y` +
  `CONFIG_SPIRAM_MODE_QUAD=y` + `CONFIG_SPIRAM_SPEED_40M=y` gets all 2 MB; ESP-IDF
  identifies the package itself.
- The red LED is G19, active-low. Once USB is unplugged it is the only liveness signal
  besides the panel, because the serial console goes with it.
- **The front button, marked M5, is G37, and the side button is G39. Both are active-low.**
  Each reads high at rest and low while held, through a pull-up on the board, so the pin is
  read with `Pull::Floating`: G34 to G39 have no internal pull resistors.
- **Battery voltage is GPIO38 on ADC1**, 12 dB attenuation, 12-bit, divider ratio 2.0, with
  line rather than curve calibration. These come from M5's own board table
  (`M5Unified/src/utility/Power_Class.cpp`, `board_M5StickCPlus2`), which is also where G4
  is confirmed as this board's hold pin.
- `esp-idf-svc` binds the **legacy** I²C driver (`W i2c: This driver is an old driver …`),
  which is worth resolving before reading the BM8563 RTC.

## Toolchain

An espup toolchain release (a nightly-based fork of `rustc`) with `esp-idf-template` targeting
`xtensa-esp32-espidf`. Edition 2024 works. `esp-idf-template`'s `[patch.crates-io]` git-HEAD
pins are unnecessary — the released `esp-idf-svc` builds fine, and a released version is
reproducible where a git HEAD is not.

The toolchain is pinned by name. espup installs a release under a name of its own:

    espup install --toolchain-version <version> --name esp-<version> --targets esp32

The channel in the device crate's `rust-toolchain.toml` names that toolchain. The
`LIBCLANG_PATH` glob in the recipe that builds names the toolchain whose clang bindgen reads,
which can be an older one.

- **Release 1.99.0.0 does not compile `std`.** Its `std` calls `libc::AT_FDCWD` on ESP-IDF, and
  the `libc` 0.2.189 it builds against has no such constant for that target. 1.98.1.0 builds.
- **`LIBCLANG_PATH` is required, and its absence is reported late.** `esp-idf-sys`'s bindgen
  step needs the Xtensa clang under
  `~/.rustup/toolchains/<toolchain>/xtensa-esp32-elf-clang/*/esp-clang/lib`. Without it the build
  fails with `unknown target triple 'xtensa'` *after* a full ESP-IDF build of around ten
  minutes, so the cause sits far above the error in the log. Glob the path in the recipe that
  builds rather than relying on a sourced shell profile.
- **`esp-idf-sys` replaces `LIBCLANG_PATH` with espup's symlink unless told not to.** Where
  ESP-IDF's own clang ships no `libclang`, the build script sets `LIBCLANG_PATH` to the target of
  `~/.espup/esp-clang`, and each `espup install` points that symlink at the toolchain it
  installed. `ESP_IDF_ESPUP_CLANG_SYMLINK=ignore` in the device crate's `.cargo/config.toml`
  keeps the recipe's `LIBCLANG_PATH`, so installing a toolchain changes nothing a build reads.
- **bindgen 0.71.1 cannot read clang 22.** Release 1.100.0.0 ships clang 22.1.4. Through it,
  `esp-idf-sys` 0.37.2's bindgen writes dozens of C structs as empty, among them `timeval`,
  `spi_transaction_t`, and `rmt_encoder_t`, and `esp-idf-hal` then fails on their missing
  fields. libclang 22 itself parses each struct whole, at the size clang 21 gives. Release
  1.100.0.0 builds with the clang 21.1.3 of release 1.98.1.0, so that clang stays installed until
  `esp-idf-sys` takes a newer bindgen.
- **The Xtensa backend crashes at random; build again.** `rustc` occasionally dies with
  `SIGSEGV` inside LLVM's Xtensa backend, seen as deeply repeated
  `XtensaSizeReduce::ReduceMBB` frames — the compiler exhausting its own stack, not a fault
  in the source. Re-running the identical build succeeds. A build that failed and then
  passed unchanged is the same input twice, so there is nothing to look for.
- **A crate depending on `esp-idf-*` cannot be host-tested at all.** `esp-idf-sys`'s build
  script aborts on a host target, with no "just build the lib" escape hatch. Anything to be
  tested on the laptop must live in a crate with no `esp-idf-*` dependency, which the device
  crate then depends on. This is what forces the core/shell split, not a preference for it.

### A device crate spells out what the workspace leaves on

A workspace dependency entry is inherited whole: a member can add features to it but cannot
turn off a default it enables. So a dependency whose defaults pull in something the device
cannot afford is written out in full, with `default-features = false`, rather than taken from
the workspace. An entry that looks needlessly spelled out is doing this, and collapsing it to
`workspace = true` puts the default back.

Two so far, both in the crates the device compiles:

- **chrono's `clock`** brings a timezone database, to read a clock the device does not have.
  The time arrives as an event instead.
- **geo's defaults** bring triangulation and a thread pool — earcutr, spade, and rayon — for
  geometry beyond the distance between two points.

### Device crates need their own workspace

A device crate builds for Xtensa and pins versions the host-targeted app does not, so it
declares its own `[workspace]` and carries its own lock. **It must then never also appear in
the app workspace's `members`.** The two together give cargo two roots for one directory, and
it refuses to load *either*. Every `cargo` command under `apps/lookout` then fails with
"multiple workspace roots found in the same workspace", while the device crate's own build
keeps working. That asymmetry is how the breakage goes unnoticed.

## The M5 libraries

M5's own C++ libraries know this board: M5Unified carries its battery divider, its hold pin
and its button wiring, and M5GFX its panel geometry. The `m5unified` crate (0.3.8) wraps them
through a flat C ABI shim, whose C++ source and ESP-IDF component wrapper ship inside
`m5unified-sys`.

The pins and offsets they would supply are already established here, and each costs a
constant. Against that, taking the libraries costs:

- **An ESP-IDF older than this board runs.** The shim's component declares `idf: >=5.0,<5.5`,
  because M5Unified and M5GFX 0.2.x bind the legacy I²C driver while 5.5 also pulls the
  driver_ng paths, and linking both aborts.
- **Vendoring the shim.** A consuming project registers it as an ESP-IDF component pointing at
  the shim's sources, and a published crate's sources sit at a registry path no CMake file can
  name. The shim's own examples reach it by relative path within its repository.
- **C++ exceptions and RTTI**, which its components require and nothing else here needs.
- **M5GFX in place of `mipidsi` and `embedded-graphics`**, so drawing goes through the C++ API
  rather than a Rust `DrawTarget`.

Worth revisiting if the IMU, the RTC, the buttons and the speaker are wanted together, when
the constants to be replaced outnumber the ones already established.

## Display

ST7789V2, driven with `mipidsi` + `embedded-graphics`. The configuration comes from M5's own
board definition in [M5GFX](https://github.com/m5stack/M5GFX/blob/master/src/M5GFX.cpp)
(`board_M5StickCPlus2`):

| | |
|---|---|
| SCLK / MOSI | G13 / G15 |
| CS / DC / RST | G5 / G14 / G12 |
| Backlight | G27 |
| Size | 135x240, **offset 52,40** |
| Colours | inverted |

- **The offset is the part that has to be right.** The controller addresses a window larger
  than the visible panel, so without it the image shifts and wraps.
- **The panel pins differ from the original StickC *Plus*** (DC 23 / RST 18 there), so
  Plus-era example code does not work here.
- **SPI tops out at 26 MHz, not the 40 MHz M5GFX quotes.** The panel is not on SPI2's IOMUX
  pins, so the signals route through the GPIO matrix, which ESP-IDF caps at 80 MHz/3 ≈
  26.67 MHz. Asking for more is rejected at `spi_bus_add_device`. The device then boot-loops
  on a secondary assert in `SpiDriver::drop`, tearing down a bus with a half-added device.
  The clock error above it is the real cause.
- **`mipidsi`'s `SpiInterface` is the right one**: 4-line serial, with a real DC pin. M5GFX
  sets `spi_3wire = true`, but that refers to its read path sharing MOSI and does not apply
  where nothing reads the panel.
- Drive the backlight high only after the first draw, so the panel never briefly shows
  whatever the controller powered up with.

## The GNSS receiver

GPS/BDS Unit v1.1 (AT6668) on the Grove port: 115200 8N1, NMEA 0183 **4.1**,
multi-constellation (`$GN*` sentences with per-system `GSV`). Cold start is around 23
seconds and needs sky view, so iteration on anything that consumes its output has to be
possible without it.

- **Never UART0.** It is the USB console, so opening it for the receiver takes the console
  with it.
- **The Stick's RX is G33.** Community sources say G32 and are wrong. Choosing wrong is
  indistinguishable from a dead peripheral. The two pins are electrically independent, so
  listening on both at once and keeping whichever carries NMEA costs nothing.
- **`RMC` carries a trailing mode/navigational-status pair** that plain 0183 examples lack,
  and its course field is empty when stationary. Fixtures written from 0183 documentation
  rather than from a capture get both wrong.
- **One fix is spread over several sentences.** `RMC` carries the date, the speed in knots — a
  nautical mile, 1,852 metres, an hour — and the course; `GGA` carries the altitude, the satellite
  count and the HDOP. The date comes only from `RMC`, so a stream says nothing placeable until its
  first one lands.
- **True UTC arrives in `ZDA`/`RMC` before any position fix**, so the wall clock can be set
  from the receiver without waiting for a fix and without the BM8563 RTC.
- **`$GPTXT,01,01,01,ANTENNA OPEN` repeats continuously even with a good fix.** It is
  external-antenna monitoring on a unit using its internal one, not a fault.
- **`UartConfig`'s default `rx_fifo_size` is 256 bytes**, too small for a receiver that
  bursts around 1.5 KB of sentences once a second. Overruns are silent: they splice two
  sentences together so the checksum fails. 4096 is comfortable.
- **Test fixtures have to come from a capture, not from the specification.** Captures are
  gitignored, since a fix records where and when someone was, and a run of them is a movement
  trace. A fixture therefore keeps a real sentence's shape with its coordinates replaced,
  recomputing the checksum the change invalidates.

### Time without a fix, and without an RTC

`SystemTime` on this board counts from the epoch at boot unless something sets it: it ticks
correctly, but the date is not real. Since the receiver reports true UTC before it has a
position, it is the better source than the BM8563 RTC, and neither NTP nor the RTC is
needed.

Build `chrono` with `default-features = false` on device. Its default `clock` feature drags
in `iana-time-zone`, which has no business here, and a core that is handed its time rather
than reading it does not need it.

### What its numbers show

**Two observations, one short session each, in one place.** Read what follows as an
indication of the error that is possible, not as a measurement of the error to expect. The
sample is far too small to characterise the receiver, and nothing here has been repeated,
varied by location, or checked against a known-good reference.

Both were taken with the receiver deliberately held still, so any motion the numbers show is
error. Neither is the best this receiver does: 13 satellites at HDOP 1.4 has been seen
outdoors with a clear sky, so read the geometry in the table as poor rather than typical:

| geometry | position wander | receiver's own speed |
|---|---|---|
| 8 satellites, HDOP 2.4 | ~1.8 m over 12 s (~1.0 m/s implied by differencing) | 0.04–0.91 knots (≤0.5 m/s) |
| 6 satellites, HDOP 4.4 | ~4.5 m/s | 4.13 knots |

Two possibilities follow, both worth designing against because the precaution is cheap:

- **Differencing position between consecutive fixes can be dominated by noise at these
  scales.** If it is, a stationary device can appear to close on a crossing fast enough to
  emit confident nonsense. The receiver's Doppler speed, or differencing over a longer
  baseline than one reading, avoids depending on the answer.
- **The Doppler speed can degrade with fix quality too**, which is the more awkward of the
  two, since it is the fallback for the first. That argues for treating fix quality as an
  input rather than a diagnostic — `RMC`/`GGA` carry HDOP and satellite count — rather than
  for trusting the second reading above.

A train at speed swamps errors of this size either way. Approach and departure —
exactly when a crossing prediction is being refined — are the low-speed regime where they
would bite.

**What would settle it:** repeated stationary sessions across locations and sky views, and a
moving session against a reference the receiver is not the source of. Until then, treat a
predictor that behaves well here as untested. Check whether the phone traces show the same
thing before assuming any of it is specific to this receiver.

## Stacks, and how overflow presents

**Stack overflow has been the cause of every hard-to-diagnose crash on this board, and it
never presents as one.** It lands as a fault in whatever code is nearby: an SPI driver once,
`memcpy` reading rodata another time, reported as an instruction-fetch-from-data
`EXCCAUSE 2`. Turn on `CONFIG_FREERTOS_WATCHPOINT_END_OF_STACK`, which traps it at the
moment of overflow and names the task.

- **The main task needs far more than the template's 8192.** A shell with a display buffer,
  a UART buffer, and a core whose model embeds a parser reaches 26,564 bytes before its loop
  has drawn anything. Rust commits a function's whole frame on entry, so the size follows from
  everything `main` declares, not from what has run. Log
  `uxTaskGetStackHighWaterMark(null)` at startup so there is a number rather than an estimate.
- **Size the stack by the headroom left over, not by the peak.** What remains after `main`'s
  own frame is what everything the loop calls into has to fit in: a display driver, a
  formatter, a parser. Startup takes about 41.7 KB. A reset of the core, which rebuilds its
  model and checks the carried crossings again, takes the peak to about 55.7 KB, and a scan
  goes no deeper. 49,152 therefore overflows on every reset. 81,920 leaves about 26 KB above
  the reset's peak.
- **Raising main's stack does nothing for a fault on another task**, which is what makes a
  NimBLE callback overflow so confusing.

## Bluetooth

NimBLE, via `esp32-nimble`, which needs `CONFIG_BT_NIMBLE_ENABLED=y` **and**
`CONFIG_BT_BLUEDROID_ENABLED=n`: Bluedroid is the ESP-IDF default, and leaving it on builds
the wrong host stack.

**Never log from a GATT callback.** Callbacks run on the NimBLE host task, whose default
stack is 4096, and Debug-formatting a connection descriptor through the ESP logger overflows
it. Keep a callback to an atomic store and report from the main loop. Two things disguise
this:

- Raising main's stack changes nothing, because main is a different task.
- It appears to crash while idle, because the host retries connections in the background and
  fires the callbacks with nobody touching anything.

## `crux_core` and the double exceptions

**The device runs `crux_core` 0.20, and every version tried double-exceptions eventually.**
0.16.2 crashes as well, so no version is pinned for stability. A newer version is still a change
to make deliberately and soak.

The faults always land inside crux's per-effect `Command`/crossbeam machinery, and the core
reaches it constantly: `App::update` returns a `Command` for every event, each allocating
channels, an `Arc`, and a slab entry.

| version | toolchain | conditions | result |
|---|---|---|---|
| 0.16.2 | 1.90.0 | BLE running, a client connected, a real fix | 30 minutes, no reboot |
| 0.16.2 | 1.90.0 | no BLE, a real fix, scanning at 1 Hz | 21 minutes over two runs, no reboot |
| 0.16.2 | 1.90.0 | — | reboots within seconds to two minutes of boot |
| 0.16.2 | 1.98.1.0 | a real fix | 33 minutes, no reboot |
| 0.16.2, geo 0.32 | 1.98.1.0 | a real fix, on a windowsill | one double exception in 52 minutes, at 9 minutes |
| 0.19 | 1.90.0 | `esp32-nimble` running | reboots every 4 seconds to 7 minutes |
| 0.19 | 1.90.0 | no BLE | ran indefinitely |
| 0.20 | 1.90.0 | no BLE, no radio of any kind | double exception on the first event |
| 0.20 | 1.98.1.0 | indoors, by a window | four double exceptions in 48 minutes, after 3, 12, 6, and 2 minutes, then 20 minutes clean |
| 0.20 | 1.100.0.0 | a real fix of 6 to 9 satellites, falling back to estimates in the last 10 minutes | 59 minutes, no reboot |
| 0.20 | 1.100.0.0 | indoors with no fix, replaying recorded journeys at 2 to 8 fixes a second | two runs, a double exception after about 1 minute and after about 11 minutes |
| 0.20 | 1.100.0.0 | indoors with a fix of 7 satellites, replaying a recorded journey and drawing its notices | a jump to address zero 30 s into the replay, then 15 minutes of live data with no reboot |
| 0.20 | 1.100.0.0 | the same code as the row above, plus one log call, indoors with no fix and no replay | more than 30 double exceptions, most within a second of startup, the longest run about 4 minutes |
| 0.20 | 1.100.0.0 | the binary of two rows above, rebuilt byte for byte, indoors with no fix, 10 minutes live then the kiosk | a double free 25 s into the sixth replay, after 20 minutes, then 6 minutes of live data with no reboot |

**BLE is not a precondition.** 0.20 faults with nothing but a UART, a display and an ADC on the
board.

The cause has never been found. Whether the faults of different versions share one cause is not
established, only that they land in the same machinery.

**The sentence that scans slows with each upgrade, on the device alone.** The timer covers the
core's handling of the sentence and nothing else, so drawing is not part of it.

| crux | geo | slowest sentence, with a fix |
|---|---|---|
| 0.16.2 | 0.31 | 8.3–8.7 ms |
| 0.16.2 | 0.32 | 119.3–119.7 ms |
| 0.20 | 0.32 | 262.2–262.8 ms |

Those three were built on 1.98.1.0. On 1.100.0.0, crux 0.20 with geo 0.32 takes 256.7–259.5 ms.

On the host, all three take 120–200 µs, and geo's haversine source is identical in 0.31 and 0.32.
The cause therefore lies in how the device build compiles or runs that code, and is not yet
found.

Three signatures, all reproducible. The double exception on 0.20 and 1.98.1.0 matches the third, with `memcpy` in the loop registers, though no `drop_in_place` frame was symbolised.

**On 1.98.1.0, every double exception stops at the same instruction, on 0.16.2 and 0.20 alike.** The PC is
`0x400912e6`, inside `_xt_context_save`, and the stack pointer is `0x3ffbb8f0` or `0x3ffbb8b0`. An
interrupt arrives while `memcpy` is in its loop, and saving the interrupted context spills a
register window whose stack pointer is zero. The spill writes 32 bytes below it, at `0xffffffe0`.
On 1.100.0.0 the PC is `0x400915d2`, also inside `_xt_context_save`, with the same spill and
`memcpy` in the loop registers.
A zero stack pointer in a saved window is a corrupted frame, not an exhausted stack. espflash
labels both addresses `rwip_heap_env`, but `0x3ffbb8f0` lies in the heap, above `_heap_start`.

**The code layout changes how often the fault strikes, but does not decide it.** One added log
call, on a path that never ran, turned 15 minutes on live data into a reboot within seconds of most
startups. Every one of those crashes had the stack pointer `0x3ffc6630`, inside the main task's
stack, which the heap holds. Removing the call rebuilt the earlier binary byte for byte. That binary
had crashed 30 s into a replay, and on the next run it lasted 20 minutes.

```
crux_core::command::Command::new → Box::new_uninit → CommandContext::spawn
  → CommandContext::clone → crossbeam_channel::Sender::clone
LoadProhibited, EXCVADDR = 0x00000000, A2 = 0x00000000     ← null `&self`
```

```
Double exception, EXCVADDR = 0xffffffe0, backtrace an endless repeat of
posix_memalign / _DoubleExceptionVector, with crossbeam Receiver::try_recv on top
```

```
Double exception, EXCCAUSE 2, EXCVADDR = 0xffffffe0, backtrace CORRUPTED after one
frame, with drop_in_place<crux_core::core::resolve::RequestHandle<()>> and memcpy in
the registers
```

The first is a null pointer dereference in a context crux has only now constructed. The second is
runaway recursion through the allocator. The third reads as a pointer 32 bytes below null,
dereferenced while a request handle is dropped.

A fourth, seen once on 1.100.0.0, jumps to address zero while the core handles an event. It came
30 s into a replay, about a second after a notice's pulse.

```
InstrFetchProhibited, PC = 0x00000000, backtrace CORRUPTED at once, with a return into
Lookout::update in A8 and memcpy in the loop registers
```

A fifth, also seen once on 1.100.0.0, is the allocator refusing a double free. The main task
frees the buffer of the `Vec<Effect>` that `Core::process_event` returned, as `Vec::extend`
consumes it, and finds the block already free. Its frames run from `0x3ffc6820` to `0x3ffca880`,
just above the `0x3ffc6630` of the double exceptions.

```
assert failed: tlsf_free tlsf.c:630 (!block_is_free(block) && "block already marked as free")
tlsf_free ← heap_caps_free ← free ← __rust_dealloc ← RawVecInner::deallocate
  ← Vec<Effect>::spec_extend(IntoIter<Effect>) ← m5plus::main
```

**The third is not a stack overflow, despite presenting as the same fault an overflow gives.**
`CONFIG_FREERTOS_WATCHPOINT_END_OF_STACK` was enabled and did not fire, and the high-water
mark logged immediately before was 22,588 bytes free of 49,152. An address near null is a
dereference, not an exhausted stack.

**Measurement ruled these out — do not re-run them:**

| Suspect | Evidence against |
|---|---|
| Stack overflow | `CONFIG_FREERTOS_WATCHPOINT_END_OF_STACK` never fired; main's high-water a constant 22,812 bytes free of 49,152 |
| NimBLE host task stack | 6,492 of 8,192 free when callbacks run; raising it and removing all logging from callbacks changed nothing |
| Heap exhaustion or fragmentation | Free heap flat to ±8 bytes and largest block identical (110,592) across 7 minutes, up to the crash |
| Heap buffer overrun | `CONFIG_HEAP_POISONING_COMPREHENSIVE` ran across crashes and never reported a damaged block |
| PSRAM in the general heap | Same crash with PSRAM disabled entirely |
| Allocation churn | Cutting events ~15× (only `RMC`/`GGA` reaching the core) did not stop it |
| Model on the fragmented heap | Same crash with the core un-boxed, back on the main task's stack |

Two options remain untried: porting to pre-`Command` crux 0.10, or dropping crux from the device
shell. The last forfeits the shared-core argument that put it there.

## Battery

Read the pin in the shell and judge it in the core, as with NMEA: what a voltage *means*
belongs where it can be tested. A whole discharge, 4.2 V down to 3.2 V, then runs as a unit
test, asserting that the indicator never reads fuller as the voltage falls, that every step
is reachable, and that a reading on a boundary does not flicker. On hardware that experiment
takes an hour and a half and cannot be repeated on demand.

Show coarse steps rather than a percentage. A lithium-polymer cell sits near 3.7 V for most
of its life, so the middle of the curve is nearly flat and a percentage implies precision
the measurement has not got. Log the raw millivolts periodically, because the steps are too
coarse to check a divider or a calibration against.

Two things about the `battery-estimator` crate:

- Its `default_curves::LIPO` is **unreachable** — the module is private. `BatteryChemistry::LiPo`
  is the public way to the same curve.
- It **clamps out-of-range voltages rather than refusing**, and has no range error in its
  API at all. A disconnected pin reading near zero comes back as a confident 0%, and a
  misread of 9 V as a confident 100%. A plausibility range in front of it turns both into
  saying nothing.

`m5unified` reports this board's cell directly, and [the M5 libraries](#the-m5-libraries)
records what taking it would cost.

## Scanning the crossings

The device holds every crossing in flash and brute-force scans the lot against each GPS fix.
The packed format is described in
[`crates/crossings/README.md`](../crates/crossings/README.md).

**A scan of 10,268 crossings costs ~8.9 ms**, against a budget of the one-second gap between
fixes — 0.89% of it. Every figure below includes parsing the sentence that carried the new
position, so each is an upper bound on the scan alone.

| profile | crossings | `opt-level` | `debug-assertions` | per scan | per crossing |
|---|---|---|---|---|---|
| dev | 5,749 | `z` | on | 7,835–8,377 µs | ~1.39 µs |
| release | 5,749 | `s` | off | 4,353–5,025 µs | ~0.82 µs |
| release | 10,268 | `s` | off | 8,894–9,004 µs | ~0.872 µs |

- **Measure on release.** It is 1.7× faster than dev, and most of that is the
  `debug-assertions` and `overflow-checks` the dev profile turns on, which put a branch on
  every arithmetic operation inside the haversine. Both opt-levels are size-oriented.
- **The scan is linear in the count.** A set that nearly doubled cost 0.872 µs per crossing
  against 0.82, the difference being the longer walk through flash. A count therefore predicts
  a scan.
- **Brute force stays settled well past this size**: around 115,000 points before a scan
  reaches a tenth of the fix interval, 1.1M before it fills it. The set would have to grow
  11× before an index is worth discussing.
- **Budget most of a microsecond per point on this board, not tens of nanoseconds.** At tens
  of nanoseconds 50k points would scan in single-digit milliseconds. At the measured rate
  they take ~44 ms.
- **The set costs flash, not RAM.** Nothing copies the columns out of flash: the reader
  borrows them where they lie. A scan therefore allocates only for what it reports, a few
  hundred bytes, and a bigger set would cost flash alone. The release app image, as
  `espflash save-image --flash-size 8mb` writes it, is 1,166,624 bytes. That is 14% of the
  8,323,072-byte app partition espflash gives an 8 MB flash. Of the image, 344,884 bytes is the
  rodata carrying the 123,060-byte set and the 63,252 bytes of replays. Nearly doubling the set
  cost 57,360 bytes of rodata and 40 bytes of static RAM.
- **Build the set into the binary rather than reading it from a filesystem.** At 123 KB
  against 8 MB the saving would be nothing. A filesystem would cost a partition table, a
  mount at boot, and a way for the device to end up holding a set that disagrees with the
  code reading it. That it is really there can be checked by searching the release binary
  for the format's magic and reading the header after it.
- **`f32` is what the board can afford.** Its FPU is single precision, so `f64` arithmetic runs
  in software, and a scan of thousands of crossings against every fix cannot pay for that. At
  these latitudes `f32` resolves about 0.42 m — finer than the fix it measures.
- **`f32` coordinates are enough.** Device and notebook agree to 0.27 m over 2.3 km, about 1
  part in 10,000, and count the same crossings within 5 km. The count is the stricter of the
  two checks, since a distance can be slightly out and still rank correctly where a
  membership question flips. The residual is what `f32` costs (~0.2 m at this latitude) plus
  the two implementations using slightly different mean earth radii. `i32` at 1e-7° would buy
  centimetres nobody can use, for a third more flash.

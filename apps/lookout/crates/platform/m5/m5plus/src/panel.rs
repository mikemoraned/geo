use domain::StateKind;
use embedded_graphics::{
    mono_font::{MonoTextStyle, MonoTextStyleBuilder, ascii::FONT_10X20},
    pixelcolor::Rgb565,
    prelude::*,
    text::Text,
};
use m5_core::{NEAREST_ON_SCREEN, ViewModel};

pub const WIDTH: u16 = 135;
pub const HEIGHT: u16 = 240;
pub const OFFSET_X: u16 = 52;
pub const OFFSET_Y: u16 = 40;

pub const SPI_MEGAHERTZ: u32 = 26;

const CHARACTERS_PER_LINE: usize = 13;
const CHARACTER_WIDTH: i32 = 10;
const CLOCK_CHARACTERS: usize = 8;
const LINE_HEIGHT: i32 = 22;
const MARGIN_X: i32 = 4;
const FIRST_LINE_Y: i32 = 20;
const CROSSINGS_Y: i32 = 130;

const TEXT: Rgb565 = Rgb565::CSS_ORANGE;
const ALERTED: Rgb565 = Rgb565::CSS_LIME_GREEN;
const PASSED: Rgb565 = Rgb565::CSS_GRAY;

pub struct Panel<D> {
    display: D,
    shown: Option<ViewModel>,
}

impl<D: DrawTarget<Color = Rgb565>> Panel<D> {
    pub fn new(display: D) -> Self {
        Self {
            display,
            shown: None,
        }
    }

    pub fn clear(&mut self) -> Result<(), D::Error> {
        self.display.clear(Rgb565::BLACK)
    }

    pub fn show(&mut self, view: ViewModel) -> Result<(), D::Error> {
        if self.shown.as_ref() == Some(&view) {
            return Ok(());
        }

        self.write(
            &format!("{:width$}", view.clock, width = CLOCK_CHARACTERS),
            MARGIN_X,
            FIRST_LINE_Y,
            TEXT,
        )?;
        self.write(
            &view.battery,
            MARGIN_X + CLOCK_CHARACTERS as i32 * CHARACTER_WIDTH,
            FIRST_LINE_Y,
            TEXT,
        )?;

        let fix = [
            (view.latitude.as_str(), FIRST_LINE_Y + LINE_HEIGHT, TEXT),
            (
                view.longitude.as_str(),
                FIRST_LINE_Y + 2 * LINE_HEIGHT,
                TEXT,
            ),
            (view.quality.as_str(), FIRST_LINE_Y + 3 * LINE_HEIGHT, TEXT),
            (view.within.as_str(), FIRST_LINE_Y + 4 * LINE_HEIGHT, TEXT),
        ];
        let nearest = (0..NEAREST_ON_SCREEN).map(|index| {
            let line = view.nearest.get(index);
            (
                line.map_or("", |line| line.text.as_str()),
                CROSSINGS_Y + index as i32 * LINE_HEIGHT,
                line.map_or(TEXT, |line| colour(line.state)),
            )
        });

        for (line, y, colour) in fix.into_iter().chain(nearest) {
            self.write(
                &format!("{line:width$}", width = CHARACTERS_PER_LINE),
                MARGIN_X,
                y,
                colour,
            )?;
        }
        self.shown = Some(view);

        Ok(())
    }

    fn write(&mut self, line: &str, x: i32, y: i32, colour: Rgb565) -> Result<(), D::Error> {
        Text::new(line, Point::new(x, y), style(colour))
            .draw(&mut self.display)
            .map(|_| ())
    }
}

fn colour(state: StateKind) -> Rgb565 {
    match state {
        StateKind::AlertedPass => ALERTED,
        StateKind::ActualPass => PASSED,
        StateKind::OutOfReach | StateKind::CandidatePass => TEXT,
    }
}

fn style(colour: Rgb565) -> MonoTextStyle<'static, Rgb565> {
    MonoTextStyleBuilder::new()
        .font(&FONT_10X20)
        .text_color(colour)
        .background_color(Rgb565::BLACK)
        .build()
}

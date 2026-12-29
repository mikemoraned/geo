use std::ops::Range;

use domain::StateKind;
use embedded_graphics::{
    mono_font::{MonoTextStyle, MonoTextStyleBuilder, ascii::FONT_10X20},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    text::Text,
};
use m5_core::pulse::Frame;
use m5_core::{NEAREST_ON_SCREEN, ViewModel};
use platform_core::notice::NoticeKind;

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
const MISSED: Rgb565 = Rgb565::CSS_RED;

pub struct Panel<D> {
    display: D,
    shown: Option<ViewModel>,
}

struct Segment {
    text: String,
    x: i32,
    y: i32,
    colour: Rgb565,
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

        for segment in segments(&view) {
            self.write(&segment)?;
        }
        self.shown = Some(view);

        Ok(())
    }

    pub fn pulse(&mut self, frame: &Frame, kind: NoticeKind) -> Result<(), D::Error> {
        self.fill(&frame.uncovered, Rgb565::BLACK)?;
        let crossing = self
            .shown
            .as_ref()
            .map(segments)
            .unwrap_or_default()
            .into_iter()
            .filter(|segment| crosses(segment, &frame.uncovered));
        for segment in crossing {
            self.write(&segment)?;
        }
        self.fill(&frame.covered, pulse_colour(kind))
    }

    fn fill(&mut self, rows: &Range<u16>, colour: Rgb565) -> Result<(), D::Error> {
        let band = Rectangle::new(
            Point::new(0, i32::from(rows.start)),
            Size::new(u32::from(WIDTH), u32::from(rows.end - rows.start)),
        );
        self.display.fill_solid(&band, colour)
    }

    fn write(&mut self, segment: &Segment) -> Result<(), D::Error> {
        Text::new(
            &segment.text,
            Point::new(segment.x, segment.y),
            style(segment.colour),
        )
        .draw(&mut self.display)
        .map(|_| ())
    }
}

fn segments(view: &ViewModel) -> Vec<Segment> {
    let padded = |text: &str| format!("{text:width$}", width = CHARACTERS_PER_LINE);
    let header = [
        Segment {
            text: format!("{:width$}", view.clock, width = CLOCK_CHARACTERS),
            x: MARGIN_X,
            y: FIRST_LINE_Y,
            colour: TEXT,
        },
        Segment {
            text: view.battery.clone(),
            x: MARGIN_X + CLOCK_CHARACTERS as i32 * CHARACTER_WIDTH,
            y: FIRST_LINE_Y,
            colour: TEXT,
        },
    ];
    let fix = [&view.latitude, &view.longitude, &view.quality, &view.within]
        .into_iter()
        .enumerate()
        .map(|(index, text)| Segment {
            text: padded(text),
            x: MARGIN_X,
            y: FIRST_LINE_Y + (index as i32 + 1) * LINE_HEIGHT,
            colour: TEXT,
        });
    let nearest = (0..NEAREST_ON_SCREEN).map(|index| {
        let line = view.nearest.get(index);
        Segment {
            text: padded(line.map_or("", |line| line.text.as_str())),
            x: MARGIN_X,
            y: CROSSINGS_Y + index as i32 * LINE_HEIGHT,
            colour: line.map_or(TEXT, |line| colour(line.state)),
        }
    });

    header.into_iter().chain(fix).chain(nearest).collect()
}

fn crosses(segment: &Segment, rows: &Range<u16>) -> bool {
    let top = segment.y - FONT_10X20.baseline as i32;
    let bottom = top + FONT_10X20.character_size.height as i32;
    top < i32::from(rows.end) && i32::from(rows.start) < bottom
}

fn colour(state: StateKind) -> Rgb565 {
    match state {
        StateKind::AlertedPass => ALERTED,
        StateKind::ActualPass => PASSED,
        StateKind::OutOfReach | StateKind::CandidatePass => TEXT,
    }
}

fn pulse_colour(kind: NoticeKind) -> Rgb565 {
    match kind {
        NoticeKind::Alerted | NoticeKind::Passed => ALERTED,
        NoticeKind::Missed => MISSED,
    }
}

fn style(colour: Rgb565) -> MonoTextStyle<'static, Rgb565> {
    MonoTextStyleBuilder::new()
        .font(&FONT_10X20)
        .text_color(colour)
        .background_color(Rgb565::BLACK)
        .build()
}

//! Speed tab: a line graph of the last five minutes of download speed.

use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

/// Samples (bytes per second, oldest first) for the whole app and for the selected item.
pub struct SpeedGraph {
    pub total: Vec<f64>,
    pub selected: Vec<f64>,
    pub total_color: Color,
    pub selected_color: Color,
    pub grid_color: Color,
    pub text_color: Color,
}

/// Samples kept: one per second for five minutes.
pub const SPEED_SAMPLES: usize = 300;

fn rate(v: f64) -> String {
    crate::ui::format::rate(v)
}

impl<Message> canvas::Program<Message> for SpeedGraph {
    type State = ();

    fn draw(&self, _state: &(), renderer: &Renderer, _theme: &Theme, bounds: Rectangle, _cursor: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        let left = 70.0;
        let plot = Size::new((w - left - 6.0).max(10.0), (h - 18.0).max(10.0));
        let max = self.total.iter().chain(&self.selected).cloned().fold(0.0, f64::max).max(1024.0) * 1.15;

        // Grid: four lines with speed labels.
        for i in 0..=4 {
            let y = 4.0 + plot.height * i as f32 / 4.0;
            frame.stroke(
                &Path::line(Point::new(left, y), Point::new(left + plot.width, y)),
                Stroke::default().with_color(self.grid_color).with_width(1.0),
            );
            frame.fill_text(Text {
                content: rate(max * (4 - i) as f64 / 4.0),
                position: Point::new(4.0, y - 6.0),
                color: self.text_color,
                size: 10.0.into(),
                ..Text::default()
            });
        }
        frame.fill_text(Text {
            content: "last 5 minutes".into(),
            position: Point::new(left, h - 14.0),
            color: self.text_color,
            size: 10.0.into(),
            ..Text::default()
        });

        let line = |samples: &[f64]| {
            Path::new(|b| {
                let n = samples.len();
                for (i, v) in samples.iter().enumerate() {
                    // Newest sample at the right edge.
                    let x = left + plot.width * (1.0 - (n - 1 - i) as f32 / (SPEED_SAMPLES - 1) as f32);
                    let y = 4.0 + plot.height * (1.0 - (*v / max) as f32);
                    if i == 0 {
                        b.move_to(Point::new(x, y));
                    } else {
                        b.line_to(Point::new(x, y));
                    }
                }
            })
        };
        if self.total.len() > 1 {
            frame.stroke(&line(&self.total), Stroke::default().with_color(self.total_color).with_width(1.8));
        }
        if self.selected.len() > 1 {
            frame.stroke(&line(&self.selected), Stroke::default().with_color(self.selected_color).with_width(1.4));
        }
        vec![frame.into_geometry()]
    }
}

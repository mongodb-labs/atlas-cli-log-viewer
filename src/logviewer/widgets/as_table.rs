use ratatui::{layout::Constraint, style::Style};

#[derive(Debug, PartialEq, Clone)]
pub struct Cell {
    pub content: String,
    pub style: Option<Style>,
}

impl From<String> for Cell {
    fn from(s: String) -> Self {
        Cell {
            content: s,
            style: None,
        }
    }
}

impl From<&str> for Cell {
    fn from(s: &str) -> Self {
        Cell {
            content: s.to_string(),
            style: None,
        }
    }
}

pub trait AsTable<const N: usize> {
    fn headers() -> [&'static str; N];
    fn column_widths() -> [Constraint; N];
    fn row_cells(&self) -> [Cell; N];
}

/// Lets `render_table` accept a borrowed view (`&[&T]`) — used by the viewer
/// to render a filtered subset without cloning entries.
impl<const N: usize, T: AsTable<N>> AsTable<N> for &T {
    fn headers() -> [&'static str; N] {
        T::headers()
    }
    fn column_widths() -> [Constraint; N] {
        T::column_widths()
    }
    fn row_cells(&self) -> [Cell; N] {
        (*self).row_cells()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::{Color, Style};

    #[test]
    fn cell_from_str_has_no_style() {
        let cell: Cell = "hello".into();
        assert_eq!(cell.content, "hello");
        assert!(cell.style.is_none());
    }

    #[test]
    fn cell_from_string_has_no_style() {
        let cell: Cell = String::from("world").into();
        assert_eq!(cell.content, "world");
        assert!(cell.style.is_none());
    }

    #[test]
    fn cell_with_explicit_style() {
        let style = Style::default().fg(Color::Red);
        let cell = Cell {
            content: "E".into(),
            style: Some(style),
        };
        assert_eq!(cell.content, "E");
        assert_eq!(cell.style, Some(style));
    }
}

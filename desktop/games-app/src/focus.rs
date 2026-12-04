//! Where the controller's focus is: each screen lays its focusable parts out in rows (the
//! header, the hero's buttons, the grid's lines…), and the directions move between them as the
//! eye expects: left and right inside a row, up and down to the nearest part of the next row.

/// A move of the controller's stick, its cross or the arrows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// The rows of a screen: the number of parts in each.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rows(pub Vec<usize>);

/// The focused part: its row and its place in the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Focus {
    pub row: usize,
    pub column: usize,
}

impl Focus {
    pub const fn at(row: usize, column: usize) -> Self {
        Self { row, column }
    }

    /// The focus kept inside `rows` after they changed (a game installed, a row gone).
    pub fn clamp(self, rows: &Rows) -> Self {
        let Some(last) = rows.0.iter().rposition(|&n| n > 0) else {
            return Self::default();
        };
        let mut row = self.row.min(last);
        while rows.0[row] == 0 && row > 0 {
            row -= 1;
        }
        let row = if rows.0[row] == 0 {
            rows.0.iter().position(|&n| n > 0).unwrap_or(0)
        } else {
            row
        };
        Self {
            row,
            column: self.column.min(rows.0[row].saturating_sub(1)),
        }
    }

    /// Where `direction` leads from here. Up and down keep the column as far as the next row
    /// allows, skipping empty rows; nothing moves past the edges.
    pub fn moved(self, rows: &Rows, direction: Direction) -> Self {
        let here = self.clamp(rows);
        let count = |row: usize| rows.0.get(row).copied().unwrap_or(0);
        match direction {
            Direction::Left => Self {
                column: here.column.saturating_sub(1),
                ..here
            },
            Direction::Right => Self {
                column: (here.column + 1).min(count(here.row).saturating_sub(1)),
                ..here
            },
            Direction::Up => (0..here.row)
                .rev()
                .find(|&r| count(r) > 0)
                .map_or(here, |row| Self {
                    row,
                    column: here.column.min(count(row) - 1),
                }),
            Direction::Down => {
                (here.row + 1..rows.0.len())
                    .find(|&r| count(r) > 0)
                    .map_or(here, |row| Self {
                        row,
                        column: here.column.min(count(row) - 1),
                    })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_inside_and_between_rows() {
        // The header (4), the hero's buttons (2), a grid of 8 in 6 columns.
        let rows = Rows(vec![4, 2, 6, 2]);
        let mut focus = Focus::at(2, 5);
        focus = focus.moved(&rows, Direction::Right);
        assert_eq!(focus, Focus::at(2, 5));
        focus = focus.moved(&rows, Direction::Down);
        assert_eq!(focus, Focus::at(3, 1));
        focus = focus.moved(&rows, Direction::Down);
        assert_eq!(focus, Focus::at(3, 1));
        focus = Focus::at(2, 4).moved(&rows, Direction::Up);
        assert_eq!(focus, Focus::at(1, 1));
        focus = focus.moved(&rows, Direction::Up);
        assert_eq!(focus, Focus::at(0, 1));
        assert_eq!(focus.moved(&rows, Direction::Up), focus);
        assert_eq!(
            Focus::at(0, 0).moved(&rows, Direction::Left),
            Focus::at(0, 0)
        );
    }

    #[test]
    fn skips_empty_rows_and_stays_inside() {
        let rows = Rows(vec![3, 0, 2]);
        assert_eq!(
            Focus::at(0, 2).moved(&rows, Direction::Down),
            Focus::at(2, 1)
        );
        assert_eq!(Focus::at(2, 0).moved(&rows, Direction::Up), Focus::at(0, 0));
        assert_eq!(Focus::at(9, 9).clamp(&rows), Focus::at(2, 1));
        assert_eq!(Focus::at(1, 0).clamp(&rows), Focus::at(0, 0));
        assert_eq!(Focus::at(1, 0).clamp(&Rows::default()), Focus::default());
        assert_eq!(Focus::at(0, 0).clamp(&Rows(vec![0, 1])), Focus::at(1, 0));
    }
}

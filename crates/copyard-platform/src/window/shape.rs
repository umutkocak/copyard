//! The shape of a window on an X server: one list of rectangles for what can be seen of it, and
//! another one for what takes the pointer. The rest of the window is not there.

use x11rb::{
    errors::ConnectionError,
    protocol::{
        shape::{ConnectionExt as _, SK, SO},
        xproto::{ClipOrdering, Rectangle, Window},
    },
    rust_connection::RustConnection,
};

use super::Pane;

/// Without panes the window is whole again.
pub fn set(
    conn: &RustConnection,
    window: Window,
    kind: SK,
    panes: Option<&[Pane]>,
) -> Result<(), ConnectionError> {
    match panes {
        Some(panes) => {
            let rows: Vec<_> = panes.iter().flat_map(rows).collect();
            conn.shape_rectangles(SO::SET, kind, ClipOrdering::UNSORTED, window, 0, 0, &rows)?;
        }
        None => {
            conn.shape_mask(SO::SET, kind, window, 0, 0, x11rb::NONE)?;
        }
    }
    Ok(())
}

/// A pane as rectangles: its middle, and thin ones that follow the round corners.
fn rows(pane: &Pane) -> Vec<Rectangle> {
    let radius = pane.radius.min(pane.width / 2.).min(pane.height / 2.).max(0.);
    let strip = |top: f32, height: f32, inset: f32| Rectangle {
        x: (pane.x + inset).round() as i16,
        y: top.round() as i16,
        width: (pane.width - 2. * inset).round().max(0.) as u16,
        height: height.round().max(0.) as u16,
    };
    let mut rows = vec![strip(pane.y + radius, pane.height - 2. * radius, 0.)];
    for step in 0..radius.round() as u32 {
        let from_middle = radius - step as f32 - 0.5;
        let inset = radius - (radius * radius - from_middle * from_middle).max(0.).sqrt();
        rows.push(strip(pane.y + step as f32, 1., inset));
        rows.push(strip(pane.y + pane.height - step as f32 - 1., 1., inset));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pane_is_cut_into_rows() {
        let pane = Pane { x: 10., y: 8., width: 100., height: 40., radius: 20. };
        let rows = rows(&pane);
        let holds = |x: i16, y: i16| {
            rows.iter().any(|row| {
                (row.x..row.x + row.width as i16).contains(&x)
                    && (row.y..row.y + row.height as i16).contains(&y)
            })
        };
        assert!(holds(60, 8) && holds(60, 47) && holds(11, 28) && holds(108, 28));
        assert!(!holds(11, 9) && !holds(108, 46) && !holds(60, 48) && !holds(9, 28));
    }
}

//! The Links tab as a picture: the note as a dot, with those that link to it on the left
//! and those it links to on the right. It is the Explore page with a note in the middle,
//! drawn by the same code, with only the titles, since that is what there is room for.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Animation, AnimationExt, AnyElement, Context, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, canvas, div, px,
};
use russmd_core::index::{Backlink, Index};
use russmd_core::{dates, explore};

use super::{COUNTING, Facts, Info, PADDING, WIDTH, arrive, grouped, nothing, page};
use crate::actions::{ExploreOpenNote, OpenBacklink, OpenNote};
use crate::motion;
use crate::theme::Palette;
use crate::tip;
use crate::workspace::Workspace;
use crate::workspace::explore::{Picture, Strand};

/// The most notes on a side, and how far apart they are.
const MOST: usize = 7;
const GAP: f32 = 27.;
const WIDEST_GAP: f32 = 38.;
/// What the words above the picture and below it take, and the overlay's tabs.
const HEAD: f32 = 24.;
const FOOT: f32 = 26.;
const TABS: f32 = 46.;
/// The note's dot, and those of the others.
const NOTE: f32 = 8.;
const DOT: f32 = 4.;

/// A note at the other end of a link.
pub(super) struct Linked {
    note: PathBuf,
    title: SharedString,
    group: PathBuf,
    /// The line of it that the link to this note is on, if it is one that links here.
    line: Option<usize>,
    /// Each links to the other.
    both: bool,
}

/// The notes that link to this one, and those it links to. One that does both is with
/// the second, as on the Explore page.
#[derive(Default)]
pub(super) struct Around {
    sides: [Vec<Linked>; 2],
    /// The folders at the top of the notes folder, which have a colour each.
    groups: BTreeSet<PathBuf>,
}

impl Around {
    pub(super) fn of(note: &Path, text: &str, backlinks: &[Backlink], index: &Index) -> Around {
        let mut here: Vec<Linked> = Vec::new();
        for link in backlinks {
            // Several links in one note are one line on the picture.
            if here.last().is_some_and(|last| last.note == link.from) {
                continue;
            }
            here.push(Linked {
                group: explore::group_of(&link.from),
                note: link.from.clone(),
                title: link.title.clone().into(),
                line: Some(link.line),
                both: false,
            });
        }
        let out: Vec<Linked> = explore::linked_from(index, note, text)
            .into_iter()
            .map(|(to, _)| Linked {
                group: explore::group_of(to),
                note: to.to_path_buf(),
                title: index.title(to).unwrap_or_default().to_owned().into(),
                line: None,
                both: here.iter().any(|link| link.note == to),
            })
            .collect();
        here.retain(|link| !out.iter().any(|other| other.note == link.note));
        Around {
            sides: [here, out],
            groups: index
                .titles()
                .map(|(rel, _)| explore::group_of(rel))
                .collect(),
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.sides.iter().all(Vec::is_empty)
    }
}

/// How many of a side's notes are shown in `room` rows: all, or all but the row that says
/// how many more there are.
fn shown(count: usize, room: usize) -> usize {
    if count <= room {
        count
    } else {
        room.saturating_sub(1)
    }
}

/// Where the note's dot is across the picture and how far out the others are. With notes
/// on one side only, the note goes to the other edge and their titles have the room.
fn across(width: f32, here: bool, out: bool) -> (f32, f32) {
    match (here, out) {
        (true, false) => (width - NOTE - 4., 78.),
        (false, true) => (NOTE + 4., 78.),
        _ => (width / 2., 40.),
    }
}

impl Workspace {
    pub(super) fn render_linked(
        &self,
        info: &Info,
        facts: &Facts,
        coming: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let around = &facts.around;
        if around.is_empty() {
            let said = if self.indexed {
                "No links to or from this note"
            } else {
                "Reading the notes…"
            };
            return page().child(nothing(said, palette)).into_any_element();
        }
        let width = WIDTH - 2. * (PADDING + 2.);
        let height = info.height - TABS - HEAD - FOOT - PADDING;
        let room = ((height / GAP) as usize).clamp(1, MOST);
        let colours = self.folder_colours(around.groups.iter().map(PathBuf::as_path), palette, cx);
        let [here, out] = &around.sides;
        let (middle, reach) = across(width, !here.is_empty(), !out.is_empty());
        let centre = (middle, height / 2.);

        let mut dots = vec![(centre.0, centre.1, NOTE, palette.accent)];
        let mut curves = Vec::new();
        let mut rows = Vec::new();
        for (side, list) in [(-1f32, here), (1., out)] {
            let few = shown(list.len(), room);
            let count = list.len().min(room);
            // A few have the room to stand apart.
            let gap = (height / count.max(1) as f32).clamp(GAP, WIDEST_GAP);
            for order in 0..count {
                let down = (order as f32 - (count as f32 - 1.) / 2.) * gap;
                // The ends of a side come in towards the note, so that it is an arc.
                let bow = 14. * (down / (GAP * 3.)).powi(2);
                let (x, y) = (centre.0 + side * (reach - bow), centre.1 + down);
                let link = list.get(order).filter(|_| order < few);
                if let Some(link) = link {
                    let colour = colours.get(&link.group).copied().unwrap_or(palette.muted);
                    dots.push((x, y, DOT, colour));
                    let from = (centre.0 + side * NOTE, centre.1 + down * 0.06);
                    let to = (x - side * (DOT + 2.), y);
                    let bend = (to.0 - from.0) * 0.55;
                    curves.push((
                        [from, (from.0 + bend, from.1), (to.0 - bend, to.1), to],
                        order,
                        link.both,
                    ));
                }
                let title = link.map_or_else(
                    || SharedString::from(format!("{} more", grouped(list.len() - few))),
                    |link| link.title.clone(),
                );
                // A day is said as the note list says it, which is shorter.
                let day = link
                    .and_then(|link| self.library.note_at(&link.note)?.daily)
                    .map(|day| dates::relative_day(day, self.today));
                let short = day.map_or_else(|| title.clone(), SharedString::from);
                let (note, line) = (
                    link.map(|link| link.note.clone()),
                    link.and_then(|link| link.line),
                );
                let hover = palette.hover;
                let row = div()
                    .id(("info-linked", rows.len()))
                    .role(Role::Button)
                    .aria_label(title.clone())
                    .size_full()
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .text_size(px(11.5))
                    .hover(move |style| style.bg(hover))
                    .child(div().w_full().truncate().child(short.clone()))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(
                            match (&note, line) {
                                (Some(note), Some(line)) => Box::new(OpenBacklink {
                                    note: note.clone(),
                                    line,
                                }),
                                (Some(note), None) => Box::new(OpenNote { note: note.clone() }),
                                _ => Box::new(ExploreOpenNote),
                            },
                            cx,
                        )
                    });
                // The dot is part of what is clicked, and the title is clear of it.
                let (near, far) = (DOT + 6., 2.);
                let room = if side < 0. { x } else { width - x } - DOT - 10.;
                let row = if side < 0. {
                    row.text_right().pr(px(2. * near - 2.)).pl(px(far))
                } else {
                    row.pl(px(2. * near - 2.)).pr(px(far))
                };
                let row = if link.is_some() {
                    // Words in this size are about this wide. The whole title is only said
                    // when there is not the room for it, since it covers the others.
                    let cut = short.chars().count() as f32 * 6.4 > room;
                    row.font_weight(FontWeight::MEDIUM)
                        .when(cut || short != title, |row| row.tooltip(tip::words(title)))
                } else {
                    row.text_color(palette.muted)
                };
                let (left, right) = if side < 0. {
                    (0., x + near)
                } else {
                    (x - near, width)
                };
                rows.push(
                    div()
                        .absolute()
                        .left(px(left))
                        .w(px(right - left))
                        .top(px(y - GAP / 2. + 1.))
                        .h(px(GAP - 2.))
                        .child(arrive(row, order + 1, info, coming)),
                );
            }
        }

        let accent = palette.accent;
        let picture = move |delta: f32| {
            let (dots, curves) = (dots.clone(), curves.clone());
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let strands = curves
                        .iter()
                        .map(|(curve, order, both)| {
                            // One after another, all of them there at the end.
                            let part = (delta * 1.6 - *order as f32 * 0.1).clamp(0., 1.);
                            Strand {
                                curve: *curve,
                                drawn: 1. - (1. - part).powi(3),
                                width: 1.5,
                                colour: accent.opacity(0.7),
                                ends: (*both, false),
                            }
                        })
                        .collect();
                    Picture::small(dots, strands, accent).paint(bounds, window, cx);
                },
            )
            .absolute()
            .size_full()
        };
        let picture = if coming && !motion::still() {
            div()
                .absolute()
                .size_full()
                .with_animation(
                    SharedString::from(format!("info-linked-in-{}", info.turn)),
                    Animation::new(motion::moving(COUNTING)),
                    move |place, delta| place.child(picture(delta)),
                )
                .into_any_element()
        } else {
            picture(1.).into_any_element()
        };

        let said =
            |said: &str, count: usize| (count > 0).then(|| format!("{said} {}", grouped(count)));
        let words = |row: gpui_kit::Div| {
            row.flex_none()
                .flex()
                .justify_between()
                .text_size(px(12.))
                .text_color(palette.secondary)
        };
        page()
            .child(
                words(div().h(px(HEAD)))
                    .child(div().children(said("Links here", here.len())))
                    .child(div().children(said("Links to", out.len()))),
            )
            .child(
                div()
                    .relative()
                    .h(px(height))
                    .flex_none()
                    .child(picture)
                    .children(rows),
            )
            .child(
                words(div().h(px(FOOT)).items_end().mx(px(-7.)))
                    .child(div())
                    .child(self.render_explore_button(palette)),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_side_with_too_many_keeps_a_row_to_say_so() {
        assert_eq!(shown(0, 7), 0);
        assert_eq!(shown(7, 7), 7);
        assert_eq!(shown(8, 7), 6);
        assert_eq!(shown(3, 1), 0);
    }

    #[test]
    fn a_note_that_links_both_ways_is_shown_once() {
        let index = Index::of_texts([
            ("Work/One.md", "# One\n\n[[Two]] and [[Three]], [[Two]]\n"),
            ("Two.md", "# Two\n\n[[One]]\n\n[[One]]\n"),
            ("Home/Three.md", "# Three\n"),
            ("Home/Four.md", "# Four\n\n[[One]] and [[One]]\n"),
        ]);
        let note = Path::new("Work/One.md");
        let text = "# One\n\n[[Two]] and [[Three]], [[Two]]\n";
        let around = Around::of(note, text, &index.backlinks(note), &index);
        let titles = |side: usize| -> Vec<(&str, bool)> {
            around.sides[side]
                .iter()
                .map(|link| (link.title.as_ref(), link.both))
                .collect()
        };
        assert_eq!(titles(0), [("Four", false)]);
        assert_eq!(titles(1), [("Two", true), ("Three", false)]);
        assert_eq!(around.groups.len(), 3);
    }
}

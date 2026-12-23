//! SVG drawings that play by stepping from one still frame to the next, as terminal
//! recordings do (the plan, section 3.27).
//!
//! The renderer the app draws SVG with takes no notice of animation: `@keyframes` and
//! every other `@` rule are passed over. In a recording every frame is hidden until its
//! moment comes, so what is left is an empty window. This reads the style sheet, finds
//! when each frame shows, and writes the drawing as it stands at each of those moments,
//! with nothing in it that moves.
//!
//! Only what can be told apart without guessing is taken: one length for the whole, steps
//! and not a glide, and no property but those that show, hide or colour a part. Anything
//! else is not a flipbook, and stays the still drawing it was.

use std::collections::BTreeMap;
use std::time::Duration;

/// The most frames a drawing may have.
const MAX_FRAMES: usize = 1000;

/// A drawing that plays.
#[derive(Clone, Debug)]
pub struct Flipbook {
    svg: String,
    /// Where in `svg` a style sheet is put to make it one frame.
    end: usize,
    frames: Vec<Frame>,
    loops: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Frame {
    css: String,
    lasts: Duration,
}

impl Flipbook {
    /// The frames of a drawing, or `None` when it is not one that steps between them.
    pub fn read(svg: &str) -> Option<Flipbook> {
        let end = svg.rfind("</svg>")?;
        let sheet = Sheet::read(svg);
        let frames = sheet.frames()?;
        Some(Flipbook {
            svg: svg.to_owned(),
            end,
            frames,
            loops: sheet.loops()?,
        })
    }

    /// How many frames there are: always two or more.
    pub fn count(&self) -> usize {
        self.frames.len()
    }

    /// Whether it starts again when it ends. One that does not stays on its last frame.
    pub fn loops(&self) -> bool {
        self.loops
    }

    /// How long a frame is shown for.
    pub fn lasts(&self, frame: usize) -> Duration {
        self.frames
            .get(frame)
            .map_or(Duration::ZERO, |frame| frame.lasts)
    }

    /// The whole drawing as it is while one frame shows.
    pub fn svg(&self, frame: usize) -> Option<String> {
        Some(styled(&self.svg, self.end, &self.frames.get(frame)?.css))
    }
}

/// The drawing as it should be seen when it is not playing: as it asks to be for someone
/// who wants less motion, or else its last frame. `None` when it says nothing about
/// either, and is to be drawn as it is.
pub fn still(svg: &str) -> Option<String> {
    let end = svg.rfind("</svg>")?;
    let sheet = Sheet::read(svg);
    let css = if sheet.less_motion.is_empty() {
        sheet.frames()?.pop()?.css
    } else {
        sheet.less_motion
    };
    Some(styled(svg, end, &css))
}

fn styled(svg: &str, end: usize, css: &str) -> String {
    let (before, after) = svg.split_at(end);
    format!("{before}<style>{css}</style>{after}")
}

// ----- The style sheet ---------------------------------------------------------------------

/// What a drawing's style sheets say about how it moves.
#[derive(Default)]
struct Sheet {
    /// Which keyframes each selector plays, in the order written.
    plays: Vec<(String, String)>,
    /// Every value given for the length, the timing and the rest, whoever it is for.
    timing: BTreeMap<&'static str, Vec<String>>,
    keyframes: BTreeMap<String, Vec<Stop>>,
    /// The rules for someone who has asked for less motion.
    less_motion: String,
}

struct Stop {
    /// How far through, from 0 to 100.
    at: f64,
    sets: Vec<(String, String)>,
}

impl Sheet {
    fn read(svg: &str) -> Sheet {
        let mut sheet = Sheet::default();
        for css in style_sheets(svg) {
            let css = without_comments(&css);
            for (prelude, body) in blocks(&css) {
                sheet.rule(prelude, body);
            }
        }
        sheet
    }

    fn rule(&mut self, prelude: &str, body: &str) {
        let Some(at_rule) = prelude.strip_prefix('@') else {
            self.selector(prelude, body);
            return;
        };
        let name = at_rule
            .split(|c: char| c.is_whitespace() || c == '(')
            .next()
            .unwrap_or_default();
        let rest = at_rule[name.len()..].trim();
        match name {
            "keyframes" | "-webkit-keyframes" => {
                self.keyframes.insert(unquoted(rest), stops(body));
            }
            "media" => {
                let asks: String = rest.split_whitespace().collect();
                // What goes back into the drawing is text in XML, and only plain text.
                if asks == "(prefers-reduced-motion:reduce)" && !body.contains(['<', '&']) {
                    self.less_motion.push_str(body.trim());
                }
            }
            _ => {}
        }
    }

    fn selector(&mut self, selector: &str, body: &str) {
        for (property, value) in declarations(body) {
            let mut time = |property, value: &str| {
                self.timing
                    .entry(property)
                    .or_default()
                    .push(value.to_owned());
            };
            match property.as_str() {
                "animation-name" => self.play(selector, &value),
                "animation-duration" => time("duration", &value),
                "animation-timing-function" => time("steps", &value),
                "animation-iteration-count" => time("count", &value),
                "animation-delay" => time("delay", &value),
                "animation-direction" => time("direction", &value),
                "animation-fill-mode" => time("fill", &value),
                "animation-play-state" => time("state", &value),
                "animation" => {
                    let mut name = "none".to_owned();
                    let mut times = ["duration", "delay"].into_iter();
                    for word in words(&value) {
                        if seconds(&word).is_some() {
                            if let Some(which) = times.next() {
                                time(which, &word);
                            }
                        } else if word.starts_with("step")
                            || word.starts_with("cubic-bezier(")
                            || word.starts_with("linear")
                            || word.starts_with("ease")
                        {
                            time("steps", &word);
                        } else if word == "infinite" || word.parse::<f64>().is_ok() {
                            time("count", &word);
                        } else if ["forwards", "backwards", "both"].contains(&word.as_str()) {
                            time("fill", &word);
                        } else if ["normal", "reverse", "alternate", "alternate-reverse"]
                            .contains(&word.as_str())
                        {
                            time("direction", &word);
                        } else if ["running", "paused"].contains(&word.as_str()) {
                            time("state", &word);
                        } else {
                            name = word;
                        }
                    }
                    self.play(selector, &name);
                }
                _ => {}
            }
        }
    }

    fn play(&mut self, selector: &str, name: &str) {
        self.plays.retain(|(who, _)| who != selector);
        if name != "none" {
            self.plays.push((selector.to_owned(), unquoted(name)));
        }
    }

    /// The one value given for something, or `default` when none is. `None` when parts of
    /// the drawing are given different ones: which part has which is not worked out here.
    fn one<'a>(&'a self, what: &str, default: &'a str) -> Option<&'a str> {
        let Some(values) = self.timing.get(what) else {
            return Some(default);
        };
        let first = values.first()?;
        values
            .iter()
            .all(|value| value == first)
            .then_some(first.as_str())
    }

    fn loops(&self) -> Option<bool> {
        match self.one("count", "1")? {
            "infinite" => Some(true),
            // Played once, and left at the end.
            "1" => matches!(self.one("fill", "none")?, "forwards" | "both").then_some(false),
            _ => None,
        }
    }

    fn frames(&self) -> Option<Vec<Frame>> {
        let length = seconds(self.one("duration", "")?).filter(|length| *length > 0.)?;
        let steps: String = self.one("steps", "ease")?.split_whitespace().collect();
        let steps = matches!(
            steps.as_str(),
            "step-end" | "steps(1)" | "steps(1,end)" | "steps(1,jump-end)"
        );
        let plain = steps
            && seconds(self.one("delay", "0s")?)? == 0.
            && self.one("direction", "normal")? == "normal"
            && self.one("state", "running")? == "running"
            && self.loops().is_some();
        if !plain {
            return None;
        }

        let mut parts = Vec::new();
        let mut moments = vec![0.];
        for (selector, name) in &self.plays {
            if selector.contains(['<', '&', ':', '@']) {
                return None;
            }
            // A name with no keyframes plays nothing.
            let Some(stops) = self.keyframes.get(name) else {
                continue;
            };
            if !stops.iter().flat_map(|stop| &stop.sets).all(can_step) {
                return None;
            }
            // What the last moment sets is never seen: the first follows it at once.
            moments.extend(stops.iter().map(|stop| stop.at).filter(|at| *at < 100.));
            parts.push((selector.as_str(), stops));
        }
        moments.sort_by(f64::total_cmp);
        moments.dedup();
        if moments.len() > MAX_FRAMES {
            return None;
        }

        let mut frames: Vec<Frame> = Vec::with_capacity(moments.len());
        for (index, moment) in moments.iter().enumerate() {
            let until = moments.get(index + 1).copied().unwrap_or(100.);
            let lasts = Duration::try_from_secs_f64(length * (until - moment) / 100.).ok()?;
            let css = css_at(&parts, *moment);
            match frames.last_mut() {
                Some(last) if last.css == css => last.lasts += lasts,
                _ => frames.push(Frame { css, lasts }),
            }
        }
        (frames.len() > 1).then_some(frames)
    }
}

/// Whether a property can be set for the length of a frame, and to this value. These are
/// the ones the renderer reads from a style sheet that show, hide or colour a part.
fn can_step((property, value): &(String, String)) -> bool {
    let known = ["opacity", "visibility", "display", "fill", "stroke"];
    known.contains(&property.as_str())
        && !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " .,#%()-".contains(c))
}

/// The rules that make the drawing what it is at one moment.
fn css_at(parts: &[(&str, &Vec<Stop>)], moment: f64) -> String {
    let mut hidden: Vec<&str> = Vec::new();
    let mut css = String::new();
    for (selector, stops) in parts {
        let mut now: BTreeMap<&str, &str> = BTreeMap::new();
        for stop in stops.iter().filter(|stop| stop.at <= moment) {
            now.extend(stop.sets.iter().map(|(what, to)| (&**what, &**to)));
        }
        let clear = now
            .get("opacity")
            .is_some_and(|value| value.parse::<f64>() == Ok(0.));
        if clear {
            hidden.push(selector);
        } else if !now.is_empty() {
            css.push_str(selector);
            css.push('{');
            for (what, to) in now {
                css.push_str(what);
                css.push(':');
                css.push_str(to);
                css.push(';');
            }
            css.push('}');
        }
    }
    if !hidden.is_empty() {
        // Looks the same as clear, and the renderer does not then set the text of every
        // other frame only to throw it away: half the time for a recording of ten.
        css.push_str(&hidden.join(","));
        css.push_str("{display:none}");
    }
    css
}

// ----- Reading CSS -------------------------------------------------------------------------

/// The text of every `<style>` in the drawing.
fn style_sheets(svg: &str) -> Vec<String> {
    let mut sheets = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find("<style") {
        rest = &rest[start + "<style".len()..];
        let Some((tag, after)) = rest.split_once('>') else {
            break;
        };
        rest = after;
        if tag.ends_with('/') {
            continue;
        }
        let Some((css, after)) = after.split_once("</style") else {
            break;
        };
        sheets.push(css.replace("<![CDATA[", "").replace("]]>", ""));
        rest = after;
    }
    sheets
}

fn without_comments(css: &str) -> String {
    let mut kept = String::with_capacity(css.len());
    let mut rest = css;
    while let Some((before, after)) = rest.split_once("/*") {
        kept.push_str(before);
        rest = after.split_once("*/").map_or("", |(_, after)| after);
    }
    kept.push_str(rest);
    kept
}

/// Each `prelude { body }` at the top of some CSS. A body may have blocks of its own.
fn blocks(css: &str) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    let (mut from, mut open, mut depth) = (0, 0, 0usize);
    let mut quote = None;
    for (at, c) in css.char_indices() {
        match (quote, c) {
            (Some(mark), _) => {
                if c == mark {
                    quote = None;
                }
            }
            (None, '"' | '\'') => quote = Some(c),
            (None, '{') => {
                if depth == 0 {
                    open = at;
                }
                depth += 1;
            }
            (None, '}') if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    found.push((css[from..open].trim(), &css[open + 1..at]));
                    from = at + 1;
                }
            }
            // The end of an `@import`, which has no block.
            (None, ';') if depth == 0 => from = at + 1,
            _ => {}
        }
    }
    found
}

/// Each `property: value` in a rule, without `!important`.
fn declarations(body: &str) -> Vec<(String, String)> {
    split_outside(body, |c| c == ';')
        .into_iter()
        .filter_map(|line| {
            let (property, value) = line.split_once(':')?;
            let value = value.trim();
            let value = value.strip_suffix("!important").unwrap_or(value);
            Some((
                property.trim().to_ascii_lowercase(),
                value.trim().to_owned(),
            ))
        })
        .collect()
}

fn words(value: &str) -> Vec<String> {
    split_outside(value, char::is_whitespace)
        .into_iter()
        .map(|word| word.trim().to_owned())
        .filter(|word| !word.is_empty())
        .collect()
}

/// Splits text, but not inside brackets or quotes.
fn split_outside(text: &str, at: impl Fn(char) -> bool) -> Vec<&str> {
    let (mut depth, mut quote, mut from) = (0usize, None, 0);
    let mut pieces = Vec::new();
    for (index, c) in text.char_indices() {
        match (quote, c) {
            (Some(mark), _) => {
                if c == mark {
                    quote = None;
                }
            }
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => depth = depth.saturating_sub(1),
            (None, _) if depth == 0 && at(c) => {
                pieces.push(&text[from..index]);
                from = index + c.len_utf8();
            }
            _ => {}
        }
    }
    pieces.push(&text[from..]);
    pieces
}

/// The stops of some keyframes, in order.
fn stops(body: &str) -> Vec<Stop> {
    let mut stops = Vec::new();
    for (places, sets) in blocks(body) {
        for place in places.split(',') {
            let at = match place.trim() {
                "from" => Some(0.),
                "to" => Some(100.),
                place => place
                    .strip_suffix('%')
                    .and_then(|number| number.trim().parse().ok())
                    .filter(|at| (0. ..=100.).contains(at)),
            };
            if let Some(at) = at {
                stops.push(Stop {
                    at,
                    sets: declarations(sets),
                });
            }
        }
    }
    stops.sort_by(|a, b| a.at.total_cmp(&b.at));
    stops
}

fn seconds(value: &str) -> Option<f64> {
    let (number, scale) = match value.strip_suffix("ms") {
        Some(number) => (number, 0.001),
        None => (value.strip_suffix('s')?, 1.),
    };
    number
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
        .map(|number| number * scale)
}

fn unquoted(name: &str) -> String {
    name.trim().trim_matches(['"', '\'']).to_owned()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A recording as terminal-svg writes one, cut down to three frames.
    fn recording(count: &str, more: &str) -> String {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\"><style>@font-face{{font-family:'A';src:url(data:font/woff2;base64,d09GMg==) format('woff2')}}\
             .f{{opacity:0;animation-duration:4s;animation-timing-function:step-end;animation-iteration-count:{count}}}{more}\
             #f0{{animation-name:k0}}#f1{{animation-name:k1}}#f2{{animation-name:k2}}\
             @keyframes k0{{0%{{opacity:1}}25%{{opacity:0}}}}\
             @keyframes k1{{0%{{opacity:0}}25%{{opacity:1}}37.5%{{opacity:0}}}}\
             @keyframes k2{{0%{{opacity:0}}37.5%{{opacity:1}}}}\
             @media (prefers-reduced-motion:reduce){{.f{{animation:none}}#f2{{opacity:1}}}}</style>\
             <g class=\"f\" id=\"f0\"/><g class=\"f\" id=\"f1\"/><g class=\"f\" id=\"f2\"/></svg>\n"
        )
    }

    fn sheet(css: &str) -> String {
        format!("<svg><style>{css}</style><g/></svg>")
    }

    #[test]
    fn a_recording_is_read_as_its_frames_and_how_long_each_lasts() {
        let book = Flipbook::read(&recording("infinite", "")).unwrap();
        assert_eq!(book.count(), 3);
        assert!(book.loops());
        let lasts: Vec<u128> = (0..3).map(|at| book.lasts(at).as_millis()).collect();
        assert_eq!(lasts, [1000, 500, 2500]);
        assert!(
            book.svg(1)
                .unwrap()
                .ends_with("<style>#f1{opacity:1;}#f0,#f2{display:none}</style></svg>\n")
        );
        assert!(book.svg(3).is_none());
    }

    #[test]
    fn a_recording_that_plays_once_stays_at_its_end() {
        let once = recording("1", ".f{animation-fill-mode:forwards}");
        assert!(!Flipbook::read(&once).unwrap().loops());
        // With nothing to hold it there it would vanish, so it is left still.
        assert!(Flipbook::read(&recording("1", "")).is_none());
        assert!(Flipbook::read(&recording("3", "")).is_none());
    }

    #[test]
    fn a_still_is_what_the_drawing_shows_for_less_motion_or_else_its_last_frame() {
        let whole = recording("infinite", "");
        assert!(
            still(&whole)
                .unwrap()
                .ends_with("<style>.f{animation:none}#f2{opacity:1}</style></svg>\n")
        );
        let without = whole.replace("prefers-reduced-motion:reduce", "min-width:1px");
        assert!(
            still(&without)
                .unwrap()
                .ends_with("<style>#f2{opacity:1;}#f0,#f1{display:none}</style></svg>\n")
        );
        // A drawing that glides has a still too, if it says what it is.
        let glides = sheet(
            "g{animation:k 1s linear infinite}@keyframes k{to{opacity:0}}\
             @media (prefers-reduced-motion: reduce){g{opacity:.5}}",
        );
        assert!(Flipbook::read(&glides).is_none());
        assert!(still(&glides).unwrap().contains("<style>g{opacity:.5}"));
        assert!(still(&sheet("g{fill:red}")).is_none());
        assert!(still("not a drawing").is_none());
    }

    #[test]
    fn the_short_form_and_other_ways_to_write_steps_are_read() {
        let css = "/* } */ #a{animation:'blink' 800ms steps(1, end) infinite}\
                   @keyframes blink{from{visibility:hidden}50%,75%{visibility:visible}to{visibility:hidden}}";
        let book = Flipbook::read(&sheet(&format!("<![CDATA[{css}]]>"))).unwrap();
        // 50% and 75% are the same picture, and the end is never seen.
        assert_eq!(book.count(), 2);
        assert_eq!(book.lasts(1), Duration::from_millis(400));
        assert!(book.svg(0).unwrap().contains("#a{visibility:hidden;}"));
    }

    #[test]
    fn what_does_not_step_plainly_is_left_alone() {
        let good = "#a{animation:k 1s step-end infinite}@keyframes k{0%{opacity:0}50%{opacity:1}}";
        assert!(Flipbook::read(&sheet(good)).is_some());
        for (from, to) in [
            ("step-end", "linear"),
            ("step-end ", ""),
            ("step-end", "steps(4)"),
            ("1s", "1s 2s"),
            ("1s", "0s"),
            ("infinite", "infinite alternate"),
            ("50%{opacity:1}", "50%{transform:scale(2)}"),
            ("50%{opacity:1}", "50%{opacity:url(<x>)}"),
            ("@keyframes k", "@keyframes other"),
            ("#a{", "#b{animation:k 2s}#a{"),
            ("#a{", "#a:hover{"),
        ] {
            let css = good.replacen(from, to, 1);
            assert!(Flipbook::read(&sheet(&css)).is_none(), "{css}");
        }
        assert!(Flipbook::read("<svg/>").is_none());
        assert!(Flipbook::read("<svg><style>#a{animation:k").is_none());
    }

    #[test]
    fn a_drawing_with_more_frames_than_can_be_held_is_left_alone() {
        let css = |count: usize| {
            let stops: String = (0..count)
                .map(|at| {
                    let place = at as f64 * 100. / count as f64;
                    format!("{place}%{{opacity:{}}}", at % 2)
                })
                .collect();
            sheet(&format!(
                "#a{{animation:k 1s step-end infinite}}@keyframes k{{{stops}}}"
            ))
        };
        assert_eq!(Flipbook::read(&css(1000)).unwrap().count(), 1000);
        assert!(Flipbook::read(&css(1001)).is_none());
    }
}

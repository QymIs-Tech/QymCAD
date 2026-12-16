//! The program's own windows driven by hand, in real frames: a window keeps its place when the language changes, the
//! window is deaf while the system asks for a file and only then, the help follows its contents, goes back and
//! searches inside its articles.

use qymcad_harness::{Button, DragPath, Driver, Fixture};
use qymcad_phrase::key;

/// The window of the libraries of the Machining closed by its cross.
pub(crate) fn close_libraries(driver: &mut Driver) {
    let title = driver.say(key!("cam-kits-title"));
    close_window(driver, &title);
}

/// The window titled `title` closed by the cross of its title: the button standing rightmost on its top line.
pub(crate) fn close_window(driver: &mut Driver, title: &str) {
    let shown = driver.window(title).unwrap_or_else(|| panic!("the window {title:?} is open"));
    let top = egui::Rect::from_min_max(shown.min, egui::pos2(shown.max.x, shown.min.y + 30.0));
    let cross = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "Button")
        .filter_map(|node| node.bounds)
        // whole on the line: a button of a panel the window stands over reaches out from under its edge
        .filter(|rect| top.contains_rect(*rect))
        .max_by(|a, b| a.right().total_cmp(&b.right()))
        .unwrap_or_else(|| panic!("the window {title:?} has a cross"));
    driver.click(cross.center()).expect("the cross is pressed");
    assert!(driver.window(title).is_none(), "the cross closes {title:?}");
}

/// The settings window opened from the Windows menu, where it stands.
fn settings_place(driver: &Driver) -> egui::Rect {
    let title = driver.say(key!("win-settings"));
    driver.window(&title).unwrap_or_else(|| panic!("the settings window, titled {title:?}, is on screen"))
}

/// A WINDOW KEEPS ITS PLACE WHEN THE LANGUAGE CHANGES: the settings opened from the menu, carried by the title far from
/// where the program put them, then every other language of the catalogue chosen in them in turn - the window stands
/// where the person put it in each, in the frame of the click and the frames after.
#[test]
fn the_settings_window_stays_where_it_was_put_whatever_the_language() {
    let mut driver = crate::start("window-place-languages");
    driver.menu(&[key!("menu-windows"), key!("win-settings")]).expect("Windows -> Settings");
    driver.settle().expect("the program comes to rest");
    let opened = settings_place(&driver);
    let grip = egui::pos2(opened.center().x, opened.top() + 12.0);
    let path = DragPath { from: grip, to: grip + egui::vec2(240.0, 140.0), button: Button::Primary, steps: None };
    driver.drag(&path).expect("the title is dragged");
    let put = settings_place(&driver);
    assert!((put.min - opened.min).length() > 200.0, "GUARD: the drag carried the window from {opened:?} to {put:?}");
    let languages: Vec<String> = driver.harness().language_names();
    assert!(languages.len() > 1, "GUARD: the catalogue holds more than one language");
    for name in languages.iter().rev().chain(languages.first()) {
        let at = driver
            .widgets(name)
            .into_iter()
            .filter(|node| node.role != "Label")
            .filter_map(|node| node.bounds)
            .find(|rect| put.contains(rect.center()))
            .unwrap_or_else(|| panic!("the general page of the settings lists {name}"));
        driver.click(at.center()).expect("the language is chosen");
        let after = settings_place(&driver);
        driver.settle().expect("the program comes to rest");
        let later = settings_place(&driver);
        assert!((after.min - put.min).length() < 0.5, "{name}: the window went from {put:?} to {after:?}");
        assert!((later.min - put.min).length() < 0.5, "{name}: and later to {later:?}");
    }
    driver.quit();
}

/// What a gesture is checked by while the system's chooser of a file stands open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gesture {
    /// F1: the help opens.
    HelpKey,
    /// A click on the File menu: its items show.
    FileMenu,
}

/// Whether `gesture`, given now, did its work; what it opened is closed again.
fn gesture_works(driver: &mut Driver, gesture: Gesture) -> bool {
    match gesture {
        Gesture::HelpKey => {
            driver.key(egui::Key::F1).expect("the key is given");
            let opened = driver.harness().dialog_open("help");
            if opened {
                let title = driver.say(key!("help-title"));
                close_window(driver, &title);
            }
            opened
        }
        Gesture::FileMenu => {
            let file = driver.say(key!("menu-file"));
            let at = driver.place_of(&file).expect("the menu bar has File");
            driver.click(at).expect("the click lands");
            let new = driver.say(key!("start-new-part"));
            let opened = !driver.widgets(&new).is_empty();
            if opened {
                driver.escape().expect("Esc closes the menu");
            }
            opened
        }
    }
}

/// THE PROGRAM IS DEAF WHILE THE SYSTEM ASKS FOR A FILE, and only then: every gesture works with no chooser open, does
/// nothing while File -> Open waits for its answer, and works again once the chooser is walked away from.
#[test]
fn the_window_is_deaf_while_the_system_asks_for_a_file_and_only_then() {
    let mut driver = crate::start("deaf-while-asked");
    for gesture in [Gesture::HelpKey, Gesture::FileMenu] {
        assert!(gesture_works(&mut driver, gesture), "{gesture:?}: does nothing with no chooser open");
        driver.menu(&[key!("menu-file"), key!("file-open")]).expect("File -> Open");
        driver.settle().expect("the program comes to rest");
        assert!(!driver.harness().os().asked().is_empty(), "GUARD: File -> Open asks the system for a file");
        assert!(!gesture_works(&mut driver, gesture), "{gesture:?}: answered behind the open chooser");
        let _sent = driver.harness().os().answer(qymcad_home::Chosen::Nothing);
        driver.settle().expect("the program comes to rest");
        assert!(gesture_works(&mut driver, gesture), "{gesture:?}: the window stayed deaf after the chooser went");
    }
    driver.quit();
}

/// The bottom of the button `words`: the line of the head of an article.
fn edge_top(driver: &Driver, words: &str) -> f32 {
    driver.widgets(words).into_iter().filter_map(|node| node.bounds).map(|rect| rect.bottom()).fold(0.0, f32::max)
}

/// The left edge of the leftmost words drawn right of `from` inside `area`, points.
fn leftmost_words(driver: &Driver, area: egui::Rect, from: f32) -> Option<f32> {
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "Label")
        .filter_map(|node| node.bounds)
        .filter(|rect| area.contains(rect.center()) && rect.left() > from)
        .map(|rect| rect.left())
        .reduce(f32::min)
}

/// THE HELP FROM THE MENU: its first page drawn beside the contents, a row of the contents opening its article, Back
/// returning to where the person came from and only there (a second click on the article shown adds nothing), the
/// search finding an article by a word of its text and saying when it finds nothing, and the text of an article kept
/// off the edge of its panel.
#[test]
fn the_help_shows_its_contents_follows_them_back_and_searches_inside_the_articles() {
    let mut driver = crate::start("help-window");
    driver.menu(&[key!("menu-help"), key!("help-title")]).expect("Help -> Help");
    driver.settle().expect("the program comes to rest");
    let title = driver.say(key!("help-title"));
    let area = driver.window(&title).expect("the help opens from the menu");
    let back = driver.say(key!("help-back"));
    let rows: Vec<String> = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role != "Label" && node.bounds.is_some_and(|rect| area.contains(rect.center())))
        .filter(|node| node.bounds.is_some_and(|rect| rect.left() < area.left() + 260.0))
        .filter_map(|node| node.label.clone())
        .filter(|words| !words.is_empty())
        .collect();
    assert!(rows.len() > 5, "the contents list the articles: {rows:?}");
    let chosen = rows[rows.len() / 2].clone();
    driver.press_words(&chosen).expect("a row of the contents");
    driver.press_words(&chosen).expect("the same row again");
    let body = leftmost_words(&driver, area, area.left() + 250.0).expect("the article is drawn");
    let edge = driver
        .widgets(&back)
        .into_iter()
        .filter_map(|node| node.bounds)
        .map(|rect| rect.left())
        .reduce(f32::min)
        .expect("the article has Back");
    assert!(body >= edge + 4.0, "the text of the article stands {:.1} points from its panel's edge", body - edge);
    let headed = |driver: &Driver| {
        driver.widgets(&chosen).iter().any(|node| {
            node.role == "Label"
                && node
                    .bounds
                    .is_some_and(|rect| rect.left() > area.left() + 260.0 && rect.top() < edge_top(driver, &back))
        })
    };
    assert!(headed(&driver), "the article of {chosen:?} is shown under its title");
    driver.press_words(&back).expect("Back");
    assert!(!headed(&driver), "Back left the article of {chosen:?}");
    driver.press_words(&back).expect("Back again");
    assert!(!headed(&driver), "a second click on the same row went into the way back");
    let search = driver.say(key!("help-search"));
    let field = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "TextInput" && node.bounds.is_some_and(|rect| area.contains(rect.center())))
        // the search of the tree may stand behind the window: each is named by its own words
        .filter(|node| node.label.as_deref() == Some(search.as_str()))
        .find_map(|node| node.bounds)
        .unwrap_or_else(|| panic!("the help has its search {search:?}"));
    driver.click(field.center()).expect("the search is clicked");
    driver.type_text("zzqqxxnothing").expect("a word no article holds");
    driver.settle().expect("the program comes to rest");
    let none = driver.harness().say(
        &qymcad_phrase::Phrase::new(key!("help-nothing-found"))
            .with("q", qymcad_phrase::Arg::Text("zzqqxxnothing".to_owned())),
    );
    assert!(!driver.widgets(&none).is_empty(), "the search says it found nothing");
    driver.quit();
}

/// A number of the settings as the released program shows it: its page, and the words of its control.
struct NumberShown {
    page: qymcad_phrase::Key,
    shows: String,
}

/// EVERY NUMBER OF THE SETTINGS READS AS THE RELEASED PROGRAM'S, on a fresh home: a dragged value with its unit after
/// it (seconds, millimetres, degrees), a word where the number means a word (zero cores: all but one), on the page
/// the map of the settings puts it on; and the layout of the mouse says what it does on a line under its list.
#[test]
fn every_number_of_the_settings_reads_as_the_released_one() {
    // the settings as they come: the cores of the kernel at their factory word
    let home = qymcad_harness::CheckHome::under(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")), "settings-numbers")
        .expect("a home of the check");
    let machine = qymcad_harness::Machine {
        kernel: qymcad_harness::KernelWorkers::AsFactory,
        ..qymcad_harness::Machine::of(home)
    };
    let mut driver = Driver::start(machine).expect("the program starts");
    let seconds = driver.say(key!("unit-seconds"));
    let mm = driver.say(key!("unit-mm-suffix"));
    let deg = driver.say(key!("unit-deg-suffix"));
    let shown = [
        NumberShown { page: key!("settings-sec-files"), shows: format!("180{seconds}") },
        NumberShown { page: key!("settings-sec-system"), shows: driver.say(key!("settings-kernel-threads-auto")) },
        NumberShown { page: key!("settings-sec-files"), shows: "40".to_owned() },
        NumberShown { page: key!("settings-sec-view"), shows: "115".to_owned() },
        NumberShown { page: key!("settings-sec-view"), shows: format!("35.5{deg}") },
        NumberShown { page: key!("wb-sketch"), shows: format!("1{mm}") },
        NumberShown { page: key!("wb-sketch"), shows: format!("15{deg}") },
    ];
    let mut wrong = Vec::new();
    for number in &shown {
        driver.settings_page(number.page).expect("the page of the settings");
        let found =
            driver.harness().seen().nodes.iter().any(|node| node.value.as_deref() == Some(number.shows.as_str()));
        if !found {
            let values: Vec<String> =
                driver.harness().seen().nodes.iter().filter_map(|node| node.value.clone()).collect();
            wrong.push(format!("{:?} does not show {:?}; the values shown: {values:?}", number.page, number.shows));
        }
    }
    driver.settings_page(key!("settings-sec-mouse")).expect("the page of the mouse");
    let layout = qymcad_settings::items_of::<qymcad_settings::MouseNav>();
    let first = layout.first().and_then(|item| item.hint).expect("the layout of the program says what it does");
    if driver.widgets(&driver.say(first)).is_empty() {
        wrong.push("the layout of the mouse does not say what it does under its list".to_owned());
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    driver.quit();
}

/// The buttons of the line of `caption` on the page shown, left to right, by their words, and the words of the labels
/// between them.
fn line_of(driver: &Driver, caption: &str) -> Vec<String> {
    let label = driver
        .widgets(caption)
        .into_iter()
        .filter(|node| node.role == "Label")
        .find_map(|node| node.bounds)
        .unwrap_or_else(|| panic!("the caption {caption:?} is on the page"));
    let beside =
        |rect: egui::Rect| rect.left() > label.right() && (rect.center().y - label.center().y).abs() < label.height();
    let mut on_line: Vec<OnLine> = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role != "TextRun" && node.bounds.is_some_and(beside))
        .filter_map(|node| {
            let words = node.label.clone().or_else(|| node.value.clone())?;
            Some(OnLine { left: node.bounds?.left(), said: format!("{}:{words}", node.role) })
        })
        .collect();
    on_line.sort_by(|a, b| a.left.total_cmp(&b.left));
    on_line.into_iter().map(|widget| widget.said).collect()
}

/// A widget on the line of a caption: where it starts, and its role with its words.
struct OnLine {
    left: f32,
    said: String,
}

/// THE SIZE OF THE LABELS OF DIMENSIONS IS STEPPED AS THE RELEASED WINDOW STEPS IT: on the Sketch's page a minus, the
/// number, a plus after its name; the plus raises it by one.
#[test]
fn the_size_of_the_labels_of_dimensions_is_a_minus_the_number_and_a_plus() {
    let mut driver = crate::start("settings-dim-font");
    driver.settings_page(key!("wb-sketch")).expect("the page of the sketch");
    let caption = driver.say(key!("settings-dim-font"));
    let minus = format!("Button:{}", egui_phosphor::regular::MINUS);
    let plus = format!("Button:{}", egui_phosphor::regular::PLUS);
    let line = line_of(&driver, &caption);
    assert_eq!(line, vec![minus.clone(), "Label:13".to_owned(), plus.clone()], "the line of the size");
    let at = driver.widgets(egui_phosphor::regular::PLUS).into_iter().rev().find_map(|node| node.bounds);
    driver.click(at.expect("the plus").center()).expect("the plus is pressed");
    driver.settle().expect("the program comes to rest");
    assert_eq!(line_of(&driver, &caption), vec![minus, "Label:14".to_owned(), plus], "the plus raises it by one");
    driver.quit();
}

/// EVERY PICTURE OF THE HELP IS DRAWN: the help opened from the menu shows the pictures of its first page, and every
/// article of its contents, followed in turn, draws its pictures and its animations instead of saying a picture cannot
/// be shown.
#[test]
fn every_picture_of_the_help_is_drawn() {
    let mut driver = crate::start("help-pictures");
    driver.menu(&[key!("menu-help"), key!("help-title")]).expect("Help -> Help");
    driver.settle().expect("the program comes to rest");
    let title = driver.say(key!("help-title"));
    let area = driver.window(&title).expect("the help opens from the menu");
    let marker = "\u{1}";
    let missing = driver.harness().say(
        &qymcad_phrase::Phrase::new(key!("help-picture-missing"))
            .with("path", qymcad_phrase::Arg::Text(marker.to_owned())),
    );
    let (before, after) = missing.split_once(marker).expect("the words of a missing picture name its path");
    let pictures = |driver: &Driver| {
        driver
            .harness()
            .seen()
            .nodes
            .iter()
            .filter(|node| node.role == "Image")
            .filter(|node| node.bounds.is_some_and(|rect| area.intersects(rect)))
            .count()
    };
    let unshown = |driver: &Driver| -> Vec<String> {
        driver
            .harness()
            .seen()
            .nodes
            .iter()
            .filter_map(|node| node.label.clone().or_else(|| node.value.clone()))
            .filter(|words| words.contains(before) && words.contains(after))
            .collect()
    };
    let front = pictures(&driver);
    // The second picture of the first page stands below the fold, where the toolkit lays no widget.
    assert!(front >= 1, "the first page of the help draws its picture, drew {front}");
    let rows: Vec<String> = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role != "Label" && node.bounds.is_some_and(|rect| area.contains(rect.center())))
        .filter(|node| node.bounds.is_some_and(|rect| rect.left() < area.left() + 260.0))
        .filter_map(|node| node.label.clone())
        .filter(|words| !words.is_empty())
        .collect();
    let mut wrong = unshown(&driver);
    let mut drawn = front;
    for row in &rows {
        if driver.press_words(row).is_err() {
            continue;
        }
        wrong.extend(unshown(&driver).into_iter().map(|said| format!("{row}: {said}")));
        drawn += pictures(&driver);
    }
    assert!(wrong.is_empty(), "pictures not shown: {wrong:#?}");
    assert!(drawn > front, "no article of the contents drew a picture past the first page");
    driver.quit();
}

/// The articles of the workbenches that tell of a matter no single command opens: the drives and limits of joints set
/// in the box of a joint, the check of interferences switched on the path bar, the references to a neighbour taken in
/// context.
const CONCEPTS: [&str; 3] = ["assembly/03-limits-drives", "assembly/05-interference", "assembly/06-external-refs"];

/// EVERY ARTICLE OF A WORKBENCH IS OPENED BY A COMMAND OF THE REGISTRY, OR IS ITS OVERVIEW OR A MATTER OF [`CONCEPTS`]:
/// an article of a tool the program no longer has is caught here, as the registry catches a tool with no article. The
/// sections of the workbenches - sketch, part, assembly - in English, against the article of every command the program
/// registers.
#[test]
fn every_article_of_a_workbench_is_opened_by_a_command_or_is_its_overview_or_a_concept() {
    let driver = crate::start("help-articles-of-commands");
    let opened: Vec<qymcad_help::ArticleId> = driver
        .harness()
        .commands()
        .into_iter()
        .filter_map(|command| match command.help {
            qymcad_tool::ArticleRef::Builtin(id) => Some(id),
            qymcad_tool::ArticleRef::Plugin(_) => None,
        })
        .collect();
    driver.quit();
    let help = qymcad_help::HelpIndex::embedded();
    let english = help.language(&[qymcad_phrase::LanguageCode::english()]);
    let benches = ["sketch", "part", "assembly"];
    let stray: Vec<String> = help
        .every_article(&english)
        .into_iter()
        .map(|entry| entry.id)
        .filter(|id| id.section().is_some_and(|section| benches.contains(&section.as_str())))
        .filter(|id| !id.is_overview() && !CONCEPTS.contains(&id.as_str()) && !opened.contains(id))
        .map(|id| id.as_str().to_owned())
        .collect();
    assert!(stray.is_empty(), "articles of the workbenches no command opens: {stray:?}");
}

/// F1 WITH A TOOL IN HAND OPENS THE ARTICLE OF THAT TOOL, whichever workbench's button put it there, as the released
/// F1 answered about the button pressed (`help_for_context`): the help opens on the heading of the tool's own article,
/// not on its first page.
#[test]
fn f1_with_a_tool_in_hand_opens_the_article_of_that_tool() {
    let mut faults = Vec::new();
    for code in [qymcad_tool::code!("extrude"), qymcad_tool::code!("fillet")] {
        let mut driver = crate::start(&format!("f1-{code}"));
        Fixture::Block.build(&mut driver).expect("the block");
        let tool = driver.tool("part", code.clone()).expect("the tool");
        let help = driver.harness().spec(&tool).map(|spec| spec.head.help).expect("the tool's spec");
        let qymcad_tool::ArticleRef::Builtin(article) = help else { panic!("{code}: a built-in tool has its article") };
        let heading: String = driver
            .harness()
            .help_article(&article)
            .and_then(|blocks| {
                blocks.into_iter().find_map(|block| {
                    if let qymcad_help::Block::Heading { spans, .. } = block {
                        Some(spans.into_iter().map(|span| span.text).collect())
                    } else {
                        None
                    }
                })
            })
            .unwrap_or_else(|| panic!("{code}: the article {article:?} has a heading"));
        driver.take(&tool).expect("taken");
        driver.key(egui::Key::F1).expect("F1");
        if !driver.harness().dialog_open("help") {
            faults.push(format!("{code}: F1 opened no help"));
        } else if driver.widgets(&heading).is_empty() {
            faults.push(format!("{code}: the help does not show {heading:?}, the heading of {article:?}"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE OPACITY OF THE BAR OF TOOLS TAKES HOLD AT ONCE: on the page of the panels its slider is led down to its least,
/// and the bar is seen through: the view drawn under it shows in the pixels of its ground. The released shell was
/// built afresh from the settings each frame (`panel_places.rs`). Reported behaviour: the opacity did nothing.
#[test]
fn the_opacity_of_the_bar_of_tools_takes_hold_at_once() {
    let mut driver = crate::start("bar-opacity");
    Fixture::Block.build(&mut driver).expect("the block");
    let bar = driver.harness().tools_bar_laid().expect("the bar of tools is drawn");
    let before = driver.harness().window_picture().expect("a picture of the window").picture;
    driver.settings_page(qymcad_phrase::key!("settings-sec-panels")).expect("the page of the panels");
    let row = driver.say(qymcad_phrase::key!("settings-bar-opacity"));
    let window = driver.settings_window().expect("the settings window");
    // the page wheeled down, as a person does, until the slider on the line of the row's words is in sight
    let mut slider = None;
    for _ in 0..20 {
        let seen = driver.harness().seen();
        let label = seen
            .nodes
            .iter()
            .filter(|node| qymcad_harness::words_of(node) == Some(row.as_str()))
            .find_map(|node| node.bounds);
        let found = label.and_then(|label| {
            seen.nodes.iter().filter(|node| node.role == "Slider").filter_map(|node| node.bounds).min_by(|a, b| {
                (a.center().y - label.center().y).abs().total_cmp(&(b.center().y - label.center().y).abs())
            })
        });
        if let Some(rect) = found.filter(|rect| rect.max.y < window.max.y - 8.0) {
            slider = Some(rect);
            break;
        }
        driver.wheel(window.center() + egui::vec2(120.0, 0.0), -3.0).expect("the page wheeled down");
        driver.settle().expect("settled");
    }
    let from = slider.expect("the slider of the opacity in sight").center();
    let path = DragPath { from, to: from - egui::vec2(600.0, 0.0), button: Button::Primary, steps: Some(12) };
    driver.drag(&path).expect("the slider led to its least");
    driver.close_settings_if_open().expect("the settings closed");
    driver.settle().expect("settled");
    let opacity = driver.harness().settings().map(|settings| settings.layout.bar.opacity.0);
    let after = driver.harness().window_picture().expect("a picture of the window").picture;
    driver.quit();
    assert_eq!(opacity, Some(30), "the slider led to its least");
    // the ground of the bar seen through: the model and the grid under it show where the bar was a flat ground
    let size = before.size();
    let in_bar = |at: &qymcad_raster::PixelAt| {
        let point = |n: u32| qymcad_math::single(f64::from(n));
        bar.contains(egui::pos2(point(at.column), point(at.row)))
    };
    let changed = (0..size.height)
        .flat_map(|row| (0..size.width).map(move |column| qymcad_raster::PixelAt { column, row }))
        .filter(in_bar)
        .filter(|at| before.at(*at) != after.at(*at))
        .count();
    assert!(changed > 0, "the bar at 30 percent looks as it did opaque");
}

/// THE SETTINGS WINDOW KEEPS ITS WIDTH on the page of the mouse, which holds the table of the keys: sixty frames
/// later it stands as wide as it opened. Reported behaviour: the window crept to the right on its own, frame after
/// frame.
#[test]
fn the_settings_window_keeps_its_width_on_the_page_of_the_mouse() {
    let mut driver = crate::start("settings-width");
    driver.settings_page(key!("settings-sec-mouse")).expect("the page of the mouse");
    let opened = driver.settings_window().expect("the settings window").width();
    let mut widest = opened;
    driver.frames_seen(60, |driver| {
        if let Ok(window) = driver.settings_window() {
            widest = widest.max(window.width());
        }
    });
    driver.quit();
    assert!(widest <= opened + 0.5, "the window opened {opened} wide and grew to {widest}");
}

/// A PANEL FOLDS INTO A SQUARE AND UNFOLDS: the button in the lower corner of the tree pressed, the tree is drawn no
/// more and a square with its icon stands at the left of the view; the square pressed, the tree stands where it stood.
/// Every panel folds into a square button by a button in its corner and comes back by a press.
#[test]
fn a_panel_folds_into_a_square_and_unfolds() {
    let mut driver = crate::start("panel-folds");
    Fixture::Block.build(&mut driver).expect("the block");
    let tree = driver.harness().panel_laid("tree").expect("the tree is drawn");
    driver.click(tree.right_bottom() - egui::vec2(12.0, 12.0)).expect("the button that folds the tree pressed");
    driver.settle().expect("settled");
    let folded = driver.harness().panel_laid("tree");
    let square = driver.widget(egui_phosphor::regular::TREE_STRUCTURE).and_then(|node| node.bounds);
    let unfolded = square.map(|square| {
        driver.click(square.center()).expect("the square pressed");
        driver.settle().expect("settled");
        driver.harness().panel_laid("tree")
    });
    driver.quit();
    assert_eq!(folded, None, "the tree folded is drawn no more");
    let square = square.expect("a square with the icon of the tree stands over the view");
    assert!(square.left() >= tree.left(), "the square stands at the left of the view: {square:?}");
    assert_eq!(unfolded.flatten(), Some(tree), "the square pressed, the tree stands where it stood");
}

/// THE NAMES OF THE GROUPS STAND ON THE BAR WHEN THE SETTINGS SHOW THEM, in words, as the released bar wrote them over
/// their buttons: on a part and in a sketch, the row "Names of the groups on the bar" of the page of the bar of tools
/// ticked - the caption of a group of the bar ("New" of the Part, "Edit" of the Sketch) stands on the bar, and no code
/// of a group ("edit") does. Reported behaviour: the tick left only the room of the names; then the bar of a sketch
/// read the codes of its groups.
#[test]
fn the_names_of_the_groups_stand_on_the_bar_when_the_settings_show_them() {
    use crate::settings_rows::{SettingRow, set_row};
    /// A document and a group of its bar, by its caption and its code.
    struct Bar {
        fixture: Fixture,
        group: qymcad_phrase::Key,
        code: &'static str,
    }
    let bars = [
        Bar { fixture: Fixture::Block, group: key!("tb-group-create"), code: "create" },
        Bar { fixture: Fixture::LineInSketch, group: key!("tb-group-edit"), code: "edit" },
    ];
    let mut faults = Vec::new();
    for Bar { fixture, group, code } in bars {
        let mut driver = crate::start("settings-bar-captions");
        fixture.build(&mut driver).expect("the document");
        let caption = driver.say(group);
        // "Edit" is a menu of the window too: the caption on the bar is the one more after the tick
        let before = driver.widgets(&caption).len();
        let names = SettingRow { page: key!("settings-sec-panels"), row: key!("settings-bar-group-names") };
        set_row(&mut driver, &names, qymcad_settings::Switched::On);
        let after = driver.widgets(&caption).len();
        let coded = driver.widget(code).is_some();
        driver.quit();
        if after != before + 1 || coded {
            faults.push(format!("{caption:?}: before the tick {before}, after it {after}, the code shown {coded}"));
        }
    }
    assert!(faults.is_empty(), "the names of the groups: {faults:#?}");
}

/// THE SIGN OF A DOCUMENT OPENED IS THE CARD OF THE PROGRAM IN THE MIDDLE OF THE WINDOW, as the released splash of a
/// load (`draw_import_card`): the shipped propeller opened by File, Open - while it is read, the name of the program
/// and the words of the load stand together in the middle of the window, frame after frame, not only in the frame
/// that measures them. Reported behaviour: the work stood in a window of its own titled "In the background", without
/// the program's card.
#[test]
fn the_sign_of_a_document_opened_is_the_card_of_the_program_in_the_middle() {
    let mut driver = crate::start("work-card-middle");
    let propeller = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/propeller.qcad");
    driver.menu(&[key!("menu-file"), key!("file-open")]).expect("the open asked");
    driver.settle().expect("settled");
    let _sent = driver.harness().os().answer(qymcad_home::Chosen::Path(propeller));
    let name = driver.say(key!("app-name"));
    let words = driver.say(key!("io-loading"));
    let mut centred = 0;
    let mut screen = egui::Rect::NOTHING;
    driver.frames_seen(120, |driver| {
        let at = |said: &str| driver.widgets(said).iter().filter_map(|node| node.bounds).next_back();
        let Some(card) = [at(&name), at(&words)]
            .into_iter()
            .try_fold(egui::Rect::NOTHING, |card, seen| seen.map(|rect| card.union(rect)))
        else {
            return;
        };
        screen = driver
            .harness()
            .seen()
            .nodes
            .iter()
            .filter_map(|node| node.bounds)
            .fold(egui::Rect::NOTHING, egui::Rect::union);
        if (card.center().x - screen.center().x).abs() < 40.0 && (card.center().y - screen.center().y).abs() < 120.0 {
            centred += 1;
        }
    });
    driver.settle().expect("the document opened");
    driver.quit();
    assert!(centred >= 3, "the card of the load stood in the middle of {screen:?} for {centred} frames");
}

/// THE PANELS STAND WHERE THEY STOOD AFTER THE LANGUAGE GOES THERE AND BACK WITH A TOOL IN HAND: a block built and its
/// tree and properties seen; two hinges in an assembly, the relation taken, the language of the settings switched to
/// another and back, the tool put down; the block built again - the tree and the properties stand at the places and
/// widths they had. Reported behaviour: the properties widened under the longer words of the other language stayed
/// wide, over the part of the view a sketch was drawn in, and a click on a line there took nothing.
#[test]
fn the_panels_stand_where_they_stood_after_the_language_goes_there_and_back() {
    let mut driver = crate::start("language-panels");
    Fixture::Block.build(&mut driver).expect("a block");
    let tree = driver.say(key!("tree-title"));
    let properties = driver.say(key!("props-title"));
    let at = |driver: &Driver, words: &str| driver.widgets(words).iter().find_map(|node| node.bounds);
    let before = [at(&driver, &tree), at(&driver, &properties)];
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("two hinges");
    let relation = driver.tool("assembly", qymcad_tool::code!("relation")).expect("the relation");
    driver.take(&relation).expect("taken");
    let switch = driver.switch_language().expect("the language switched");
    driver.switch_back(switch).expect("the language switched back");
    driver.put_down().expect("put down");
    Fixture::Block.build(&mut driver).expect("a block again");
    driver.calm_frames();
    let after = [at(&driver, &tree), at(&driver, &properties)];
    driver.quit();
    assert_eq!(after, before, "the tree and the properties before the language went there and back, and after");
}

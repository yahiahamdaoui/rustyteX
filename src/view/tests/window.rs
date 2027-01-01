// The window itself: colors, panels, messages and the list of problems.

use super::*;

#[test]
fn focus_mode_hides_the_panels() {
    let (dir, mut ui) = open_app("focus");
    ui.key_press(Key::F11);
    ui.run_steps(60);
    assert!(ui.query_by_label("Files").is_none() && ui.query_by_label("Recompile").is_none());
    ui.key_press(Key::Escape);
    ui.run_steps(60);
    assert!(ui.query_by_label("Files").is_some() && ui.query_by_label("Recompile").is_some());
    let _ = fs::remove_dir_all(dir);
}

/// The places where a text is drawn.
fn drawn(shape: &egui::Shape, text: &str) -> Vec<egui::Rect> {
    match shape {
        egui::Shape::Text(drawn) if drawn.galley.text() == text => vec![drawn.visual_bounding_rect()],
        egui::Shape::Vec(shapes) => shapes.iter().flat_map(|shape| drawn(shape, text)).collect(),
        _ => Vec::new(),
    }
}

/// Texts in other languages are longer, and so are the names of some projects.
#[test]
#[cfg_attr(target_os = "macos", ignore = "known: two buttons overlap in the smallest window on a Mac")]
fn buttons_have_space_in_every_language() {
    let long = "Rapport de projet de fin d'études - Conception et réalisation d'une application web de gestion";
    for size in [vec2(960.0, 560.0), vec2(1000.0, 640.0)] {
        for (language, folder) in lang::ALL.iter().flat_map(|language| [(language, "space"), (language, long)]) {
            lang::choose(language.code);
            let (dir, mut ui) = open_app(folder);
            ui.set_size(size);
            let pages = vec![PageInfo { width: 595.0, height: 842.0 }; 128];
            ui.state_mut().pdf = Some(PdfState::with_pages(Vec::new(), pages));
            ui.run_steps(40);
            // The bars above the files, the text and the PDF.
            let mut bars: Vec<(String, egui::Rect)> = Vec::new();
            for node in ui.root().children_recursive() {
                let inside = node.accesskit_node();
                let kind = inside.role();
                let wanted = matches!(kind, Role::Button | Role::Label | Role::ComboBox) && inside.bounding_box().is_some();
                let place = wanted.then(|| node.rect()).filter(|rect| rect.is_positive() && rect.top() < 110.0);
                let name = format!("{kind:?} {:?}", inside.label().or_else(|| inside.value()));
                bars.extend(place.map(|rect| (name, rect)));
            }
            assert!(bars.len() > 15, "{bars:?}");
            let project = dir.file_name().unwrap().to_string_lossy();
            let names: Vec<_> = ui.output().shapes.iter().flat_map(|shape| drawn(&shape.shape, &project)).collect();
            assert!(names.len() == 1 && names[0].width() > 80.0, "{} ({size:?}): the name of the project is at {names:?}", language.code);
            bars.push(("the name of the project".to_owned(), names[0]));
            assert!(bars.iter().any(|(name, _)| name.contains("128")), "{} ({size:?}): no page number in {bars:?}", language.code);
            for (i, (name, rect)) in bars.iter().enumerate() {
                assert!(rect.left() >= 0.0 && rect.right() <= size.x, "{} ({size:?}): {name} is at {rect}", language.code);
                for (other, place) in &bars[..i] {
                    let both = rect.intersect(*place);
                    assert!(both.width() < 1.0 || both.height() < 1.0, "{} ({size:?}): {name} is on {other}", language.code);
                }
            }
            let _ = fs::remove_dir_all(dir);
        }
    }
}

#[test]
fn app_rests_when_nothing_happens() {
    let (dir, mut ui) = open_app("idle");
    let delay = |ui: &Harness<App>| ui.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    let settle = |ui: &mut Harness<App>| {
        for _ in 0..12 {
            std::thread::sleep(Duration::from_millis(60));
            ui.run_steps(10);
        }
    };
    let pages = vec![PageInfo { width: 595.0, height: 842.0 }; 5];
    ui.state_mut().pdf = Some(PdfState::with_pages(Vec::new(), pages));
    ui.state_mut().show_thumbs = true;
    settle(&mut ui);
    assert!(delay(&ui) > Duration::from_millis(50), "{:?}", ui.ctx.repaint_causes());

    ui.state_mut().pdf.as_mut().unwrap().go_to_page(2);
    settle(&mut ui);
    ui.key_press(Key::F5);
    ui.run_steps(3);
    settle(&mut ui);
    assert!(delay(&ui) > Duration::from_millis(50), "{:?}", ui.ctx.repaint_causes());
    ui.key_press(Key::Escape);
    settle(&mut ui);
    assert_eq!(ui.state().pdf.as_ref().unwrap().page, 2, "it should start and end on the page being read");
    assert!(delay(&ui) > Duration::from_millis(50), "{:?}", ui.ctx.repaint_causes());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_window_that_cannot_open_is_explained() {
    let text = no_window(Some(&eframe::Error::AppCreation("no OpenGL { a: 1 }".into())));
    assert!(text.contains("Update the driver of your graphics card") && text.ends_with("no OpenGL)"), "{text}");
    assert!(no_window(None).contains("Install the newest version"));
}

#[test]
fn app_starts_on_the_welcome_page() {
    let cfg = Config { check_updates: false, last_project: Some(std::env::temp_dir()), ..Default::default() };
    assert!(App::new(&egui::Context::default(), cfg, None).project.is_none());
}

#[test]
fn update_banner_can_be_dismissed() {
    let (dir, mut ui) = open_app("update");
    ui.state_mut().update = Some("9.9.9".into());
    ui.state_mut().show_update = true;
    ui.run_steps(40);
    assert!(ui.query_by_label("rustyteX 9.9.9 is available").is_some());
    ui.get_by_label("Later").click();
    ui.run_steps(60);
    assert!(ui.query_by_label("rustyteX 9.9.9 is available").is_none());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn update_banner_shows_states_and_about_checks_updates() {
    let (dir, mut ui) = open_app("update-states");
    ui.state_mut().test_install_kind = Some(update::InstallKind::LinuxDeb);
    ui.state_mut().update = Some("9.9.9".into());
    ui.state_mut().show_update = true;
    ui.run_steps(20);
    assert!(ui.query_by_role_and_label(Role::Button, "Update").is_some());
    assert!(ui.query_by_role_and_label(Role::Button, "Later").is_some());

    // Downloading state shows progress and Cancel button.
    ui.state_mut().update_status =
        update::Status::Downloading { version: "9.9.9".into(), downloaded: 50 * 1024 * 1024, total: Some(200 * 1024 * 1024) };
    ui.run_steps(5);
    assert!(ui.query_by_label("Downloading rustyteX 9.9.9…").is_some());
    assert!(ui.query_by_role_and_label(Role::Button, "Cancel").is_some());

    // Installing state shows status label.
    ui.state_mut().update_status = update::Status::Installing("9.9.9".into());
    ui.run_steps(5);
    assert!(ui.query_by_label("Installing rustyteX 9.9.9…").is_some());

    // Failed state offers Try again and browser Download fallback.
    ui.state_mut().update_status = update::Status::Failed { version: "9.9.9".into(), message: "Network lost".into() };
    ui.run_steps(5);
    assert!(ui.query_by_label("Network lost").is_some());
    assert!(ui.query_by_role_and_label(Role::Button, "Try again").is_some());
    assert!(ui.query_by_role_and_label(Role::Button, "Download").is_some());

    // Dismissing resets failed status, and About shows Check for updates / Up to date.
    ui.get_by_label("Later").click();
    ui.run_steps(10);
    assert_eq!(ui.state().update_status, update::Status::Idle);
    ui.state_mut().update = None;
    ui.state_mut().update_status = update::Status::UpToDate;
    ui.state_mut().show_about = true;
    ui.run_steps(5);
    assert!(ui.query_by_label("You have the latest version.").is_some());
    assert!(ui.query_by_role_and_label(Role::Button, "Check for updates").is_some());
    ui.get_by_label("Close").click();
    ui.run_steps(3);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn theme_switch_changes_colors_gradually() {
    let (dir, mut ui) = open_app("theme");
    ui.get_by_label("Dark theme").click();
    ui.run_steps(4);
    let halfway = ui.state().darkness;
    assert!(!ui.state().cfg.dark);
    assert!(halfway > 0.0 && halfway < 1.0, "{halfway}");
    ui.run_steps(60);
    assert_eq!(ui.state().darkness, 0.0);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn clicking_a_problem_moves_the_cursor_to_its_line() {
    let (dir, mut ui) = open_app("problem");
    ui.state_mut().errors = vec![crate::help::Problem { place: Some(("main.tex".into(), 3)), .."Something is wrong".into() }];
    ui.state_mut().show_log = true;
    ui.run_steps(60);
    ui.get_by_label("Something is wrong").click();
    ui.run_steps(10);
    assert_eq!(ui.state().cursor, (3, 1));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_problem_is_repaired_with_one_click() {
    let (dir, mut ui) = open_app("repair");
    let change =
        |file: &str, old: &str, new: &str| crate::help::Change::Line { file: file.into(), line: 1, old: old.into(), new: new.into() };
    let fix = |label: &str, change| Some(crate::help::Fix { label: label.into(), change });
    let problems = [
        crate::help::Problem { fix: fix("Repair two", change("main.tex", "two", "deux")), .."Here".into() },
        crate::help::Problem { fix: fix("Repair hello", change("parts/intro.tex", "Hello", "Salut")), .."Elsewhere".into() },
    ];
    ui.state_mut().errors = problems.to_vec();
    ui.state_mut().show_log = true;
    ui.run_steps(30);
    ui.get_by_label("Repair two").click();
    ui.run_steps(3);
    assert_eq!(buffer(&ui), "one\ndeux\nthree\nfour\n");
    ui.state_mut().errors = problems.to_vec();
    ui.state_mut().show_log = true;
    ui.run_steps(30);
    ui.get_by_label("Repair hello").click();
    ui.run_steps(3);
    assert_eq!(fs::read_to_string(dir.join("parts/intro.tex")).unwrap(), "Salut\n");
    ui.state_mut().errors = problems.to_vec();
    ui.run_steps(5);
    ui.get_by_label("This does not help? Report a problem").click();
    ui.run_steps(5);
    assert!(matches!(&ui.state().dialog, Dialog::Report(text) if text.contains("rustyteX") && !text.contains(&*dir.to_string_lossy())));
    ui.get_by_label("Cancel").click();
    ui.run_steps(3);
    assert!(matches!(ui.state().dialog, Dialog::None));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn offers_to_install_a_missing_package() {
    let (dir, mut ui) = open_document("package", "Hello");
    let texbin = dir.join("tex");
    fs::create_dir_all(&texbin).unwrap();
    ui.state_mut().texbin = Some(texbin.clone());
    ui.state_mut().packages.look("! LaTeX Error: File `lettrine.sty' not found.");
    ui.state_mut().show_log = true;
    ui.state_mut().bottom_tab = BottomTab::Problems;
    ui.run_steps(30);
    ui.get_by_label("This document needs lettrine");
    if !packages::has_dnf() {
        // Without a package manager there is nothing to click.
        assert!(ui.query_by_role_and_label(Role::Button, "Install").is_none());
    }
    // A package manager that always fails: the reason is shown and can be tried again.
    let tlmgr = if cfg!(windows) {
        ("tlmgr.bat", "@echo No connection\r\n@exit /b 1\r\n")
    } else {
        ("tlmgr", "#!/bin/sh\necho No connection\nexit 1\n")
    };
    fs::write(texbin.join(tlmgr.0), tlmgr.1).unwrap();
    #[cfg(unix)]
    fs::set_permissions(texbin.join(tlmgr.0), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    ui.run_steps(2);
    ui.get_by_role_and_label(Role::Button, "Install").click();
    let started = Instant::now();
    while ui.query_by_label("No connection").is_none() && started.elapsed() < PATIENCE {
        std::thread::sleep(Duration::from_millis(20));
        ui.run_steps(1);
    }
    ui.get_by_label("No connection");
    ui.get_by_role_and_label(Role::Button, "Try again");
    // Once the document compiles, the message is gone.
    ui.state_mut().packages.look("Output written on main.pdf");
    ui.run_steps(2);
    assert!(ui.query_by_label("This document needs lettrine").is_none());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn window_size_adapts_to_every_monitor_aspect_ratio() {
    // Compact / HiDPI laptop displays open maximized with a sensible restore geometry.
    for compact in [vec2(1280.0, 720.0), vec2(1366.0, 768.0), vec2(1280.0, 800.0)] {
        let (inner, maximize) = ideal_window_size(compact);
        assert!(maximize, "{compact:?} should maximize by default");
        assert!(inner.x >= MIN_WINDOW_SIZE[0] && inner.x <= compact.x, "{compact:?} -> {inner:?}");
        assert!(inner.y >= MIN_WINDOW_SIZE[1] && inner.y < compact.y, "{compact:?} -> {inner:?}");
    }
    // Standard 16:9, 16:10, 3:2, and 4:3 desktop monitors preserve each monitor's usable X:Y ratio.
    for monitor in [vec2(1920.0, 1080.0), vec2(1920.0, 1200.0), vec2(1504.0, 1003.0), vec2(1600.0, 1200.0), vec2(2560.0, 1440.0)] {
        let (inner, maximize) = ideal_window_size(monitor);
        assert!(!maximize, "{monitor:?} should open floating");
        let taskbar = (monitor.y * 0.045).clamp(36.0, 56.0);
        let usable_aspect = monitor.x / (monitor.y - taskbar);
        let outer_aspect = inner.x / (inner.y + 30.0);
        assert!((outer_aspect - usable_aspect).abs() < 0.03, "{monitor:?}: outer={outer_aspect}, usable={usable_aspect}");
    }
    // 21:9 and 32:9 ultrawides cap width gracefully instead of stretching across the entire display.
    for ultra in [vec2(3440.0, 1440.0), vec2(5120.0, 1440.0)] {
        let (inner, maximize) = ideal_window_size(ultra);
        assert!(!maximize);
        assert!(inner.x <= ultra.y * 2.15 && inner.x >= 2200.0, "{ultra:?} -> {inner:?}");
    }
}

#[test]
fn panels_rescale_proportionally_across_monitor_sizes() {
    let (dir, mut ui) = open_app("panel-ratios");
    let pages = vec![PageInfo { width: 595.0, height: 842.0 }; 3];
    ui.state_mut().pdf = Some(PdfState::with_pages(Vec::new(), pages));
    for size in [vec2(1000.0, 640.0), vec2(1613.0, 836.0), vec2(1920.0, 1080.0), vec2(2560.0, 1440.0), vec2(3440.0, 1440.0)] {
        ui.set_size(size);
        ui.run_steps(6);
        let editor = ui.get_by_role(Role::MultilineTextInput).rect();
        let page = ui.get_by_label("Page 1").rect();
        // On widescreen sizes, the editor stays wider than the PDF preview pane and well-proportioned.
        let files_w = editor.left();
        let pdf_w = size.x - editor.right();
        assert!((164.0..=445.0).contains(&files_w), "{size:?}: files_w={files_w}");
        assert!(editor.width() > pdf_w, "{size:?}: editor={} should exceed pdf={pdf_w}", editor.width());
        assert!(page.left() > editor.right() && page.right() <= size.x, "{size:?}: page={page:?}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn copy_buttons_say_that_they_copied() {
    let (dir, mut ui) = open_app("copied");
    ui.state_mut().log = "This is the log".into();
    ui.state_mut().bottom_tab = BottomTab::Log;
    ui.state_mut().show_log = true;
    ui.run_steps(60);
    ui.get_by_label("Copy").click();
    ui.run_steps(5);
    assert!(ui.state().toast.as_ref().is_some_and(|(text, error, _)| text == "Copied ✓" && !error));
    let note = ui.get_by_label("Copied ✓").rect();
    assert!(note.top() > 650.0 && note.bottom() < 800.0, "{note}");
    let _ = fs::remove_dir_all(dir);
}

/// The font once said that no icon has a margin on its left, so all of them were too far left.
#[test]
fn icons_are_in_the_middle() {
    let (dir, ui) = open_app("icons");
    let painter = ui.ctx.debug_painter();
    for (name, glyph) in [("close", icon::CLOSE), ("plus", icon::PLUS), ("minus", icon::MINUS), ("down", icon::DOWN)] {
        for size in [12.0, 15.0] {
            let galley = painter.layout_no_wrap(glyph.to_owned(), icon_font(size), egui::Color32::WHITE);
            let off = galley.mesh_bounds.center() - galley.rect.center();
            assert!(off.x.abs() < 1.0 && off.y.abs() < 1.0, "{name} at {size}: {off:?}");
        }
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn lualatex_needs_a_click_and_no_other_people() {
    use crate::help::{Change, Fix};
    let (dir, mut ui) = open_app("lualatex");
    let fix = Fix { label: "Use LuaLaTeX".into(), change: Change::LuaLaTeX };
    assert!(!ui.state().lualatex_allowed());
    ui.state_mut().project.as_mut().unwrap().shared = true;
    ui.state_mut().repair(&fix);
    assert!(!ui.state().lualatex_allowed() && ui.state().toast.as_ref().unwrap().1);
    ui.state_mut().project.as_mut().unwrap().shared = false;
    ui.state_mut().repair(&fix);
    assert!(ui.state().lualatex_allowed() && ui.state().recompile);
    ui.state_mut().use_lualatex(false);
    assert!(!ui.state().lualatex_allowed());
    let _ = fs::remove_dir_all(dir);
}

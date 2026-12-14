//! Drives the real app headlessly: clicks, key presses and typed text, as a user would.

use crate::test_support::{sample_access_secret, strong_password};
use eframe::egui::{self, Event, Key, Modifiers, ThemePreference};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::OxbenchApp;
use crate::backend::update_check::{UpdateChecker, UpdateStatus};
use crate::panels::registry::ToolId;
use crate::panels::saved_clips::queue_capture;

fn launch() -> Harness<'static, OxbenchApp> {
    // The size the design is drawn at, so the whole sidebar is on screen.
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 820.0))
        .build_eframe(|creation_context| OxbenchApp::new(creation_context));
    harness.run();
    harness
}

/// The sidebar and the home screen both list every tool, so a label can appear more than once.
fn click_first(harness: &Harness<'_, OxbenchApp>, label: &str) {
    harness
        .get_all_by_label(label)
        .next()
        .unwrap_or_else(|| panic!("no widget labelled {label:?}"))
        .click();
}

fn active_tool(harness: &Harness<'_, OxbenchApp>) -> Option<ToolId> {
    harness.state().workspace.active_tool
}

#[test]
fn starts_on_the_home_screen() {
    let harness = launch();
    assert_eq!(active_tool(&harness), None);
    harness.get_by_label("Offline \u{b7} nothing leaves this device");
}

#[test]
fn clicking_a_tool_in_the_sidebar_shows_it() {
    let mut harness = launch();
    click_first(&harness, "Epoch Converter");
    harness.run();
    assert_eq!(active_tool(&harness), Some(ToolId::EpochConverter));
    harness.get_by_label("Current Unix time");
}

#[test]
fn home_in_the_sidebar_returns_to_the_home_screen() {
    let mut harness = launch();
    harness.state_mut().workspace.open_tool(ToolId::Bcrypt);
    harness.run();
    harness.get_by_label("Home").click();
    harness.run();
    assert_eq!(active_tool(&harness), None);
}

#[test]
fn the_toolbar_star_toggles_the_favorite() {
    let mut harness = launch();
    harness
        .state_mut()
        .workspace
        .open_tool(ToolId::HashGenerator);
    harness.run();
    harness.get_by_label("Add to favorites").click();
    harness.run();
    assert!(harness.state().workspace.is_favorite(ToolId::HashGenerator));
    harness.get_by_label("Remove from favorites");
}

/// Saved Clips loads on its own thread, so a plain `run` can end before the load's repaint arrives.
fn open_saved_clips_and_wait_for_the_load(harness: &mut Harness<'_, OxbenchApp>) {
    harness.state_mut().workspace.open_tool(ToolId::SavedClips);
    for _ in 0..1000 {
        harness.step();
        if harness.query_by_label("Opening saved clips…").is_none() {
            harness.run();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("Saved Clips did not finish loading within 10 seconds");
}

#[test]
fn move_to_vault_on_a_clip_opens_the_vault() {
    let mut harness = launch();
    open_saved_clips_and_wait_for_the_load(&mut harness);
    queue_capture(&harness.ctx, Ok("Deploy notes for Friday".to_owned()));
    harness.run();
    harness.get_by_label("Done").click();
    harness.run();
    harness.get_by_label_contains("to the Vault").click();
    harness.run();
    assert_eq!(active_tool(&harness), Some(ToolId::Vault));
}

#[test]
fn command_palette_opens_the_chosen_tool() {
    let mut harness = launch();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    harness.run();
    assert!(harness.state().palette.is_open());

    harness.event(Event::Text("jwt".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();

    assert!(!harness.state().palette.is_open());
    assert_eq!(active_tool(&harness), Some(ToolId::JwtDecoder));
}

#[test]
fn command_palette_arrow_keys_move_the_selection() {
    let mut harness = launch();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    harness.run();
    harness.key_press(Key::ArrowDown);
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(active_tool(&harness), Some(ToolId::ALL[1]));
}

#[test]
fn escape_closes_the_command_palette_without_opening_a_tool() {
    let mut harness = launch();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!harness.state().palette.is_open());
    assert_eq!(active_tool(&harness), None);
}

#[test]
fn favorite_shortcut_opens_the_favorite() {
    let mut harness = launch();
    harness
        .state_mut()
        .workspace
        .toggle_favorite(ToolId::CidrCalculator);
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num1);
    harness.run();
    assert_eq!(active_tool(&harness), Some(ToolId::CidrCalculator));
}

#[test]
fn switching_tools_keeps_the_inputs_of_the_last_one() {
    let mut harness = launch();
    harness.state_mut().workspace.open_tool(ToolId::JsonViewer);
    harness.run();
    harness.get_by_label("Load sample").click();
    harness.run();
    click_first(&harness, "Bcrypt");
    harness.run();
    click_first(&harness, "JSON Viewer");
    harness.run();
    assert_eq!(active_tool(&harness), Some(ToolId::JsonViewer));
    // Both tools are still alive, so the JSON Viewer was not rebuilt and kept its sample.
    assert_eq!(harness.state().tools.len(), 2);
}

#[test]
fn clicking_a_section_title_folds_its_tools() {
    let mut harness = launch();
    // A tool is open so the home screen, which also lists every tool, is out of the way.
    harness.state_mut().workspace.open_tool(ToolId::JsonViewer);
    harness.run();
    let sidebar_rows =
        |harness: &Harness<'_, OxbenchApp>| harness.query_all_by_label("Epoch Converter").count();
    assert_eq!(sidebar_rows(&harness), 1);
    harness.get_by_label("Data & network").click();
    harness.run();
    let data = crate::backend::workspace::SidebarSection::Category(
        crate::panels::registry::Category::Data,
    );
    assert!(harness.state().workspace.is_collapsed(data));
    assert_eq!(sidebar_rows(&harness), 0);
}

#[test]
fn next_and_previous_tool_shortcuts_follow_the_sidebar() {
    let mut harness = launch();
    let shortcut = Modifiers::COMMAND.plus(Modifiers::ALT);
    harness.key_press_modifiers(shortcut, Key::ArrowDown);
    harness.run();
    let first = crate::panels::registry::step_tool(None, 1);
    assert_eq!(active_tool(&harness), Some(first));
    harness.key_press_modifiers(shortcut, Key::ArrowDown);
    harness.run();
    assert_eq!(
        active_tool(&harness),
        Some(crate::panels::registry::step_tool(Some(first), 1))
    );
    harness.key_press_modifiers(shortcut, Key::ArrowUp);
    harness.run();
    assert_eq!(active_tool(&harness), Some(first));
}

#[test]
fn theme_button_cycles_the_theme() {
    let mut harness = launch();
    harness.get_by_label("Theme: System").click();
    harness.run();
    assert_eq!(harness.state().theme, ThemePreference::Light);
    harness.get_by_label("Theme: Light");
}

#[test]
fn settings_menu_changes_a_preference() {
    let mut harness = launch();
    assert!(harness.state().settings.should_check_for_updates);
    harness.get_by_label("Settings").click();
    harness.run();
    harness
        .get_by_role_and_label(
            egui::accesskit::Role::CheckBox,
            "Check for updates at launch",
        )
        .click();
    harness.run();
    assert!(!harness.state().settings.should_check_for_updates);
}

#[test]
fn a_newer_release_is_announced_in_the_sidebar() {
    let mut harness = launch();
    assert!(harness.query_by_label("Update available").is_none());
    harness.state_mut().updates = available_update();
    harness.run();
    harness.get_by_label("Update available");
    harness.get_by_label_contains("Get 9.9.0");
}

fn available_update() -> UpdateChecker {
    UpdateChecker::finished_with(UpdateStatus::Available {
        version: "9.9.0".to_owned(),
        page: "https://github.com/zahedul/oxbench/releases/tag/v9.9.0".to_owned(),
    })
}

/// Renders screenshots for visual review. Run explicitly:
/// `OXBENCH_SCREENSHOT_DIR=/some/dir cargo test -p oxbench-app render_screenshots -- --ignored`
#[test]
#[ignore = "writes PNG files; run on demand for visual review"]
fn render_screenshots() {
    let output_dir =
        std::env::var("OXBENCH_SCREENSHOT_DIR").unwrap_or_else(|_| "target/screenshots".to_owned());
    std::fs::create_dir_all(&output_dir).unwrap();
    for (theme, theme_name) in [(egui::Theme::Dark, "dark"), (egui::Theme::Light, "light")] {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1280.0, 820.0))
            .with_theme(theme)
            .build_eframe(|creation_context| OxbenchApp::new(creation_context));
        harness.run();
        save_render(&mut harness, &output_dir, &format!("home-new-{theme_name}"));
        harness
            .state_mut()
            .workspace
            .toggle_favorite(ToolId::JsonViewer);
        harness.state_mut().workspace.open_tool(ToolId::JwtDecoder);
        harness.state_mut().workspace.show_home();
        harness.run();
        save_render(&mut harness, &output_dir, &format!("home-{theme_name}"));

        harness.state_mut().workspace.open_tool(ToolId::JsonViewer);
        harness.run();
        harness.get_by_label("Load sample").click();
        harness.run();
        save_render(
            &mut harness,
            &output_dir,
            &format!("json-text-{theme_name}"),
        );

        harness.get_by_label("Tree").click();
        harness.run();
        save_render(
            &mut harness,
            &output_dir,
            &format!("json-tree-{theme_name}"),
        );

        harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
        harness.run();
        save_render(
            &mut harness,
            &output_dir,
            &format!("palette-all-{theme_name}"),
        );
        harness.event(Event::Text("ke".to_owned()));
        harness.run();
        save_render(&mut harness, &output_dir, &format!("palette-{theme_name}"));

        harness.key_press(Key::Escape);
        harness
            .state_mut()
            .workspace
            .open_tool(ToolId::EpochConverter);
        harness.run();
        save_render(&mut harness, &output_dir, &format!("epoch-{theme_name}"));

        harness.state_mut().workspace.open_tool(ToolId::JwtDecoder);
        harness.run();
        harness.get_by_label("Load sample").click();
        harness.run();
        save_render(&mut harness, &output_dir, &format!("jwt-{theme_name}"));
        harness
            .state_mut()
            .workspace
            .open_tool(ToolId::EpochConverter);
        harness.run();

        harness.get_by_label("Time zone").click();
        harness.run();
        save_render(
            &mut harness,
            &output_dir,
            &format!("epoch-zones-{theme_name}"),
        );
        harness.key_press(Key::Escape);

        let generators = [
            (ToolId::HashGenerator, "hash"),
            (ToolId::IdGenerator, "ids"),
            (ToolId::RandomString, "random"),
            (ToolId::PasswordGenerator, "password"),
            (ToolId::Bcrypt, "bcrypt"),
        ];
        for (tool, name) in generators {
            harness.state_mut().workspace.open_tool(tool);
            harness.run();
            save_render(&mut harness, &output_dir, &format!("{name}-{theme_name}"));
        }

        render_compare_and_network_tools(&mut harness, &output_dir, theme_name);
        render_step_eight_tools(&mut harness, &output_dir, theme_name);
        render_vault_setup(theme, &output_dir, theme_name);

        harness.state_mut().updates = available_update();
        harness
            .get_by_role_and_label(egui::accesskit::Role::Button, "Settings")
            .click();
        harness.run();
        save_render(&mut harness, &output_dir, &format!("settings-{theme_name}"));
    }
}

fn render_compare_and_network_tools(
    harness: &mut Harness<'_, OxbenchApp>,
    output_dir: &str,
    theme_name: &str,
) {
    harness.state_mut().workspace.open_tool(ToolId::TextCompare);
    harness.run();
    harness.get_by_label("Load sample").click();
    harness.run();
    save_render(harness, output_dir, &format!("compare-side-{theme_name}"));
    harness.get_by_label("Inline").click();
    harness.run();
    save_render(
        harness,
        output_dir,
        &format!("compare-unified-{theme_name}"),
    );

    harness
        .state_mut()
        .workspace
        .open_tool(ToolId::MarkdownPreviewer);
    harness.run();
    harness.get_by_label("Load sample").click();
    harness.run();
    save_render(harness, output_dir, &format!("markdown-{theme_name}"));

    harness
        .state_mut()
        .workspace
        .open_tool(ToolId::CidrCalculator);
    harness.run();
    harness.get_by_label("Load sample").click();
    harness.run();
    save_render(harness, output_dir, &format!("cidr-subnet-{theme_name}"));
    for (view, name) in [("Subnetting", "split"), ("Merge", "merge")] {
        harness.get_by_label(view).click();
        harness.run();
        if view == "Merge" {
            harness.get_by_label("Load sample").click();
            harness.run();
        }
        save_render(harness, output_dir, &format!("cidr-{name}-{theme_name}"));
    }
}

fn render_step_eight_tools(
    harness: &mut Harness<'_, OxbenchApp>,
    output_dir: &str,
    theme_name: &str,
) {
    harness.state_mut().workspace.open_tool(ToolId::QrGenerator);
    harness.run();
    harness
        .get_all_by_role(egui::accesskit::Role::MultilineTextInput)
        .next()
        .unwrap()
        .click();
    harness.run();
    harness.event(Event::Text("https://example.com/oxbench".to_owned()));
    harness.run();
    save_render(harness, output_dir, &format!("qr-{theme_name}"));

    harness.state_mut().workspace.open_tool(ToolId::LoremIpsum);
    harness.run();
    save_render(harness, output_dir, &format!("lorem-{theme_name}"));

    harness.state_mut().workspace.open_tool(ToolId::KeyPair);
    for _ in 0..50 {
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    harness.run();
    save_render(harness, output_dir, &format!("keypair-{theme_name}"));

    harness.state_mut().workspace.open_tool(ToolId::SavedClips);
    harness.run();
    let database_url = format!(
        "postgres://app:{}@db.internal:5432/app",
        crate::test_support::plain_password()
    );
    for capture in [
        "https://staging.example.com/login",
        "Meeting notes: ship the redesign on Friday",
        database_url.as_str(),
    ] {
        queue_capture(&harness.ctx, Ok(capture.to_owned()));
    }
    harness.run();
    harness.get_by_label("Done").click();
    harness.run();
    save_render(harness, output_dir, &format!("saved-clips-{theme_name}"));

    render_vault(harness, output_dir, theme_name);
}

/// A vault with a few sample items, so the Vault renders look like real use.
fn seed_sample_vault(password: &str) {
    use crate::backend::vault::entries::{Entry, EntryKind, VaultContents};
    use crate::backend::vault::sealed::{KdfCost, UnlockedVault};
    use crate::backend::vault::store::VaultStore;

    let now = chrono::Utc::now().timestamp();
    let day = 86_400;
    let item = |kind, name: &str, values: &[&str], tags: &[&str], age_days: i64| {
        let mut entry = Entry::new(
            ulid::Ulid::generate().to_string(),
            kind,
            name.to_owned(),
            now,
        );
        for (field, value) in entry.fields.iter_mut().zip(values) {
            (*value).clone_into(&mut field.value);
        }
        entry.tags = tags.iter().map(|tag| (*tag).to_owned()).collect();
        entry.updated_at = now - age_days * day;
        entry.last_used_at = now - age_days * 3600;
        entry
    };
    let contents = VaultContents {
        entries: vec![
            item(
                EntryKind::Database,
                "Postgres · prod",
                &[
                    "Postgres",
                    "db-prod.internal",
                    "5432",
                    "orders",
                    "app_rw",
                    strong_password().as_str(),
                ],
                &["prod"],
                0,
            ),
            item(
                EntryKind::Login,
                "GitHub",
                &["github.com", "ada", "hunter2-but-longer"],
                &["personal"],
                3,
            ),
            item(
                EntryKind::ApiKey,
                "Stripe · live",
                &["Stripe", "Secret key", "sk_live_51Hx9aQ2f8Ke4f2a"],
                &["prod"],
                12,
            ),
            item(
                EntryKind::SshKey,
                "Bastion",
                &["bastion.example.com", "22", "deploy"],
                &["prod"],
                30,
            ),
            item(
                EntryKind::Cloud,
                "AWS · staging",
                &["AWS", "1234-5678-9012", "AKIAEXAMPLE", "wJalrXUtnFEMI"],
                &["staging"],
                45,
            ),
            item(
                EntryKind::EnvFile,
                "api/.env.local",
                &["DATABASE_URL=postgres://localhost/dev\nREDIS_URL=redis://localhost"],
                &["staging"],
                5,
            ),
            item(
                EntryKind::SecureNote,
                "Router admin",
                &["Admin page is at 192.168.1.1"],
                &[],
                60,
            ),
        ],
        ..VaultContents::default()
    };
    let cheap = KdfCost {
        memory_kib: 64,
        passes: 1,
        lanes: 1,
    };
    let mut rng = rand::rng();
    let created = UnlockedVault::create(password, cheap, &mut rng).unwrap();
    let file = created
        .vault
        .seal(&contents.to_json().unwrap(), &mut rng)
        .unwrap();
    let folder = crate::panels::vault::vault_folder();
    let _ = std::fs::remove_dir_all(&folder);
    VaultStore::in_folder(&folder).write(&file).unwrap();
}

/// The vault at window widths where the sidebar turns to icons and the panes fold.
#[test]
#[ignore = "writes screenshots; run with --ignored"]
fn render_responsive_screenshots() {
    use egui::accesskit::Role;
    const PASSWORD: &str = "sample vault password";

    let output_dir =
        std::env::var("OXBENCH_SCREENSHOT_DIR").unwrap_or_else(|_| "target/screenshots".to_owned());
    std::fs::create_dir_all(&output_dir).unwrap();
    for width in [960.0_f32, 740.0] {
        let name = |screen: &str| format!("narrow-{screen}-{width}");
        seed_sample_vault(PASSWORD);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(width, 760.0))
            .with_theme(egui::Theme::Light)
            .build_eframe(|creation_context| OxbenchApp::new(creation_context));
        harness.state_mut().workspace.open_tool(ToolId::Vault);
        harness.run();
        save_render(&mut harness, &output_dir, &name("vault-locked"));
        harness.get_by_label("Master password").focus();
        harness.run();
        harness.get_by_label("Master password").type_text(PASSWORD);
        harness.run();
        harness.get_by_label("Unlock vault").click();
        for _ in 0..100 {
            harness.step();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        harness.run();
        save_render(&mut harness, &output_dir, &name("vault"));
        harness.get_by_label_contains("GitHub").click();
        harness.run();
        save_render(&mut harness, &output_dir, &name("vault-item"));
        harness.get_by_label("+ New item").click();
        harness.run();
        save_render(&mut harness, &output_dir, &name("vault-new-item"));
        harness.get_by_label("Cancel").click();
        harness.run();
        harness
            .get_by_role_and_label(Role::Button, "Vault settings")
            .click();
        harness.run();
        harness
            .get_by_role_and_label(Role::MenuItem, "Change master password")
            .click();
        harness.run();
        save_render(&mut harness, &output_dir, &name("vault-settings"));
    }
    render_scrolled_list(&output_dir);
}

/// The vault list in a short window, scrolled part-way with the pointer over it, so the bar and
/// both edge fades show.
fn render_scrolled_list(output_dir: &str) {
    const PASSWORD: &str = "sample vault password";
    seed_sample_vault(PASSWORD);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 520.0))
        .with_theme(egui::Theme::Light)
        .build_eframe(|creation_context| OxbenchApp::new(creation_context));
    harness.state_mut().workspace.open_tool(ToolId::Vault);
    harness.run();
    harness.get_by_label("Master password").focus();
    harness.run();
    harness.get_by_label("Master password").type_text(PASSWORD);
    harness.run();
    harness.get_by_label("Unlock vault").click();
    for _ in 0..100 {
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    harness.run();
    harness.get_by_label_contains("Bastion").scroll_to_me();
    harness.run();
    harness.get_by_label_contains("Bastion").hover();
    harness.run();
    save_render(&mut harness, output_dir, "scroll-list");
}

/// The first-use wizard, in an app with no vault yet.
fn render_vault_setup(theme: egui::Theme, output_dir: &str, theme_name: &str) {
    let _ = std::fs::remove_dir_all(crate::panels::vault::vault_folder());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 820.0))
        .with_theme(theme)
        .build_eframe(|creation_context| OxbenchApp::new(creation_context));
    harness.state_mut().workspace.open_tool(ToolId::Vault);
    harness.run();
    for (field, text) in [
        ("Master password", "sunset"),
        ("Confirm password", "sunset"),
    ] {
        harness.get_by_label(field).focus();
        harness.run();
        harness.get_by_label(field).type_text(text);
        harness.run();
    }
    harness
        .get_by_label("I understand I need my recovery key if I lose access")
        .click();
    harness.run();
    save_render(
        &mut harness,
        output_dir,
        &format!("vault-setup-{theme_name}"),
    );
    harness.get_by_label("Continue to recovery key").click();
    for _ in 0..100 {
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    harness.run();
    save_render(
        &mut harness,
        output_dir,
        &format!("vault-recovery-{theme_name}"),
    );
}

fn render_vault(harness: &mut Harness<'_, OxbenchApp>, output_dir: &str, theme_name: &str) {
    const PASSWORD: &str = "sample vault password";
    seed_sample_vault(PASSWORD);
    harness.state_mut().workspace.open_tool(ToolId::Vault);
    harness.run();
    save_render(harness, output_dir, &format!("vault-locked-{theme_name}"));
    harness.get_by_label("Master password").focus();
    harness.run();
    harness.get_by_label("Master password").type_text(PASSWORD);
    harness.run();
    save_render(
        harness,
        output_dir,
        &format!("vault-locked-filled-{theme_name}"),
    );
    harness.get_by_label("Unlock vault").click();
    for _ in 0..100 {
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    harness.run();
    save_render(harness, output_dir, &format!("vault-{theme_name}"));
    render_starred_ssh_key(harness, output_dir, theme_name);
    render_api_key(harness, output_dir, theme_name);
    render_ssh_key(harness, output_dir, theme_name);
    render_cloud_account(harness, output_dir, theme_name);
    render_wifi(harness, output_dir, theme_name);
    render_note_and_env_file(harness, output_dir, theme_name);
    render_new_database_item(harness, output_dir, theme_name);
    harness.get_by_label_contains("Lock now").click();
    harness.run();
}

/// Adds a custom field of `kind` from the Add field menu, fills it and keeps it with Enter.
fn add_custom_field(harness: &mut Harness<'_, OxbenchApp>, kind: &str, name: &str, value: &str) {
    use egui::accesskit::Role;

    harness.get_by_label_contains("Add field").scroll_to_me();
    harness.run();
    harness.get_by_label_contains("Add field").click();
    harness.run();
    harness.get_by_role_and_label(Role::MenuItem, kind).click();
    harness.run();
    type_into_last(harness, "Field name", name);
    type_into_last(harness, name, value);
    harness.key_press(egui::Key::Enter);
    harness.run();
}

fn type_into_last(harness: &mut Harness<'_, OxbenchApp>, label: &str, text: &str) {
    harness.query_all_by_label(label).last().unwrap().focus();
    harness.run();
    harness
        .query_all_by_label(label)
        .last()
        .unwrap()
        .type_text(text);
    harness.run();
}

/// A new API key, filled in like its design, with two custom fields folded into chips.
fn render_api_key(harness: &mut Harness<'_, OxbenchApp>, output_dir: &str, theme_name: &str) {
    use egui::accesskit::Role;

    harness.get_by_label("+ New item").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "API key")
        .click();
    harness.run();
    for (label, text) in [
        ("Name", "Payments API key"),
        ("Service", "Stripe"),
        ("API key", "sk_live_51HxQ2eKz8a9bQ"),
        ("Base URL", "https://api.stripe.com/v1"),
        ("Expires", "2027-03-01"),
        ("Scopes", "charges:write customers:read "),
        ("Notes", "Used by the billing service only."),
        ("Tags", "billing "),
    ] {
        type_into_last(harness, label, text);
    }
    harness.get_by_role_and_label(Role::Button, "Prod").click();
    harness.run();
    add_custom_field(harness, "Email", "Support contact", "billing@example.com");
    add_custom_field(harness, "Date", "Audit date", "2027-01-15");
    harness.get_by_label("Name").scroll_to_me();
    harness.run();
    save_render(
        harness,
        output_dir,
        &format!("vault-new-api-key-{theme_name}"),
    );
    harness.get_by_label_contains("Add field").scroll_to_me();
    harness.run();
    save_render(
        harness,
        output_dir,
        &format!("vault-new-api-key-lower-{theme_name}"),
    );
    harness
        .get_by_role_and_label(Role::Button, "Support contact")
        .click();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, "Support contact")
            .is_some(),
        "clicking a custom field's chip opens its row"
    );
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, "Support contact")
            .is_none(),
        "Enter folds the row back into its chip"
    );
    harness.get_by_label("Cancel").click();
    harness.run();
}

/// A new SSH key with a pasted private key, whose public key and type fill themselves in.
fn render_ssh_key(harness: &mut Harness<'_, OxbenchApp>, output_dir: &str, theme_name: &str) {
    use crate::backend::keypair::{KeyAlgorithm, generate_key_pair};
    use egui::accesskit::Role;
    use rand::SeedableRng;

    let pair = generate_key_pair(
        KeyAlgorithm::Ed25519,
        "deploy@10.0.4.12",
        &mut rand::rngs::StdRng::seed_from_u64(7),
    )
    .unwrap();
    harness.get_by_label("+ New item").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "SSH key")
        .click();
    harness.run();
    for (label, text) in [
        ("Name", "Deploy server"),
        ("Host", "10.0.4.12"),
        ("Port", "22"),
        ("User", "deploy"),
        ("Private key", pair.private_openssh.as_str()),
        ("Passphrase", "correct horse"),
        ("Notes", "Authorised on the staging deploy host."),
        ("Tags", "staging "),
    ] {
        type_into_last(harness, label, text);
    }
    harness.get_by_role_and_label(Role::Button, "Prod").click();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("deploy@10.0.4.12")
            .is_some(),
        "the public key, with its comment, is read from the private key"
    );
    harness.get_by_label("Name").scroll_to_me();
    harness.run();
    save_render(
        harness,
        output_dir,
        &format!("vault-new-ssh-key-{theme_name}"),
    );
    harness.get_by_label("Cancel").click();
    harness.run();
}

/// A new cloud account, filled in like its design.
fn render_cloud_account(harness: &mut Harness<'_, OxbenchApp>, output_dir: &str, theme_name: &str) {
    use egui::accesskit::Role;

    harness.get_by_label("+ New item").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Cloud account")
        .click();
    harness.run();
    for (label, text) in [
        ("Name", "AWS console"),
        ("Account ID", "4821 9037 5512"),
        ("Region", "eu-west-1"),
        (
            "Console URL",
            "https://example.signin.aws.amazon.com/console",
        ),
        ("IAM user", "iam-admin"),
        ("Password", strong_password().as_str()),
        ("Access key ID", "AKIAIOSFODNN7WQ7K"),
        ("Secret access key", sample_access_secret().as_str()),
        ("Notes", "Break-glass admin. Use the role for daily work."),
        ("Tags", "aws admin "),
    ] {
        type_into_last(harness, label, text);
    }
    harness.get_by_role_and_label(Role::Button, "Prod").click();
    harness.run();
    add_custom_field(harness, "Email", "Support contact", "cloud@example.com");
    add_custom_field(harness, "Date", "Audit date", "2027-01-15");
    harness.get_by_label("Name").scroll_to_me();
    harness.run();
    save_render(
        harness,
        output_dir,
        &format!("vault-new-cloud-{theme_name}"),
    );
    harness.get_by_label("Cancel").click();
    harness.run();
}

/// A new Wi-Fi network, filled in like its design, with its join code beside the fields.
fn render_wifi(harness: &mut Harness<'_, OxbenchApp>, output_dir: &str, theme_name: &str) {
    use egui::accesskit::Role;

    harness.get_by_label("+ New item").click();
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Wi-Fi").click();
    harness.run();
    assert!(
        harness.query_by_label("Prod").is_none(),
        "a Wi-Fi network has no environment"
    );
    for (label, text) in [
        ("Name", "Office Wi-Fi"),
        ("Network name (SSID)", "Office Floor 2"),
        ("Wi-Fi password", strong_password().as_str()),
        ("Notes", "Guest network is separate."),
        ("Tags", "shared "),
    ] {
        type_into_last(harness, label, text);
    }
    add_custom_field(harness, "Email", "Support contact", "it@example.com");
    add_custom_field(harness, "Date", "Audit date", "2027-01-15");
    harness.get_by_label("Name").scroll_to_me();
    harness.run();
    assert!(harness.query_by_label("Wi-Fi join code").is_some());
    save_render(harness, output_dir, &format!("vault-new-wifi-{theme_name}"));
    harness.get_by_label("Cancel").click();
    harness.run();
}

/// The sample SSH key starred, with the command to connect, then unstarred again so the later
/// renders keep the usual order.
fn render_starred_ssh_key(
    harness: &mut Harness<'_, OxbenchApp>,
    output_dir: &str,
    theme_name: &str,
) {
    use egui::accesskit::Role;

    harness
        .get_by_role_and_label(Role::Button, "Bastion")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Add item to favorites")
        .click();
    harness.run();
    save_render(
        harness,
        output_dir,
        &format!("vault-ssh-starred-{theme_name}"),
    );
    harness
        .get_by_role_and_label(Role::Button, "Remove item from favorites")
        .click();
    harness.run();
}

/// A secure note and an env file, filled in like their designs.
fn render_note_and_env_file(
    harness: &mut Harness<'_, OxbenchApp>,
    output_dir: &str,
    theme_name: &str,
) {
    use egui::accesskit::Role;

    harness.get_by_label("+ New item").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Secure note")
        .click();
    harness.run();
    type_into_last(harness, "Title", "Recovery codes, registrar");
    type_into_last(
        harness,
        "Note",
        "# Registrar recovery codes\n\nAccount: example.com (registrar)\n\n- A8F3-22KD\n- \
         9QZP-71LM\n- 4TXN-08VC\n\nPrinted copy is in the office safe.",
    );
    save_render(harness, output_dir, &format!("vault-new-note-{theme_name}"));
    harness.get_by_label("Cancel").click();
    harness.run();
    harness.get_by_label("+ New item").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Env file")
        .click();
    harness.run();
    type_into_last(harness, "Name", ".env, staging");
    type_into_last(harness, "File name", ".env.staging");
    for (key, value) in [
        ("DATABASE_URL", "postgres://app:pw@db/staging"),
        ("REDIS_URL", "redis://cache:6379"),
        ("SECRET_KEY_BASE", "9f2c41d0a7b3e85c"),
    ] {
        harness.get_by_label_contains("Add variable").click();
        harness.run();
        type_into_last(harness, "Variable name", key);
        type_into_last(harness, "Variable value", value);
    }
    save_render(harness, output_dir, &format!("vault-new-env-{theme_name}"));
    harness.get_by_label("Cancel").click();
    harness.run();
}

/// The new-item page, filled in like the design's database credentials.
fn render_new_database_item(
    harness: &mut Harness<'_, OxbenchApp>,
    output_dir: &str,
    theme_name: &str,
) {
    use egui::accesskit::Role;

    harness.get_by_label("+ New item").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Database")
        .click();
    harness.run();
    harness.get_by_label("Connection string").scroll_to_me();
    harness.run();
    save_render(
        harness,
        output_dir,
        &format!("vault-new-item-empty-{theme_name}"),
    );
    for (role, label, text) in [
        (Role::TextInput, "Name", "Postgres, production"),
        (Role::TextInput, "Host", "db-prod.example.internal"),
        (Role::TextInput, "Port", "5432"),
        (Role::TextInput, "Database", "orders"),
        (Role::TextInput, "Username", "app_rw"),
        (Role::PasswordInput, "Password", strong_password().as_str()),
        (
            Role::MultilineTextInput,
            "Notes",
            "Read-write role for the API. Rotate with the DBA after each release freeze.",
        ),
        (Role::TextInput, "Tags", "aws rds backend "),
    ] {
        harness.get_by_role_and_label(role, label).focus();
        harness.run();
        harness.get_by_role_and_label(role, label).type_text(text);
        harness.run();
    }
    harness.get_by_role_and_label(Role::Button, "Prod").click();
    harness.run();
    save_render(harness, output_dir, &format!("vault-new-item-{theme_name}"));
    add_custom_field(harness, "Email", "Support contact", "ops@example.com");
    add_custom_field(harness, "Secret", "Recovery PIN", "482913");
    harness.get_by_label_contains("Add field").click();
    harness.run();
    save_render(
        harness,
        output_dir,
        &format!("vault-add-field-{theme_name}"),
    );
    harness
        .get_by_role_and_label(Role::MenuItem, "Text")
        .click();
    harness.run();
    type_into_last(harness, "Field name", "support contact");
    harness
        .get_by_role_and_label(Role::Button, "Recovery PIN")
        .click();
    harness.run();
    harness.get_by_label("Show Recovery PIN").scroll_to_me();
    harness.run();
    harness.get_by_label("Show Recovery PIN").click();
    harness.run();
    harness.get_by_label("Recovery PIN").scroll_to_me();
    harness.run();
    save_render(
        harness,
        output_dir,
        &format!("vault-new-item-lower-{theme_name}"),
    );
    harness.get_by_label("Remove support contact").click();
    harness.run();
    harness.get_by_label_contains("Save to vault").click();
    harness.run();
    save_render(
        harness,
        output_dir,
        &format!("vault-saved-item-{theme_name}"),
    );
    harness.get_by_label("NOTES").scroll_to_me();
    harness.run();
    save_render(
        harness,
        output_dir,
        &format!("vault-saved-item-lower-{theme_name}"),
    );
    render_password_change(harness, output_dir, theme_name);
}

/// The settings menu, then the change-password page part filled in.
fn render_password_change(
    harness: &mut Harness<'_, OxbenchApp>,
    output_dir: &str,
    theme_name: &str,
) {
    use egui::accesskit::Role;

    harness
        .get_by_role_and_label(Role::Button, "Vault settings")
        .click();
    harness.run();
    save_render(harness, output_dir, &format!("vault-menu-{theme_name}"));
    harness
        .get_by_role_and_label(Role::MenuItem, "Change master password")
        .click();
    harness.run();
    for (label, text) in [
        ("Current password", "sample vault password"),
        ("New password", "violet-harbor-quiet"),
        ("Confirm new password", "violet-harbor-quiet"),
    ] {
        harness.get_by_label(label).focus();
        harness.run();
        harness.get_by_label(label).type_text(text);
        harness.run();
    }
    save_render(
        harness,
        output_dir,
        &format!("vault-change-password-{theme_name}"),
    );
    harness
        .get_by_label("Also create a new recovery key")
        .click();
    harness.run();
    save_render(
        harness,
        output_dir,
        &format!("vault-change-password-key-{theme_name}"),
    );
    harness
        .get_by_role_and_label(Role::Button, "Backup and export")
        .click();
    harness.run();
    save_render(harness, output_dir, &format!("vault-backup-{theme_name}"));
    harness
        .get_by_role_and_label(Role::Button, "Auto-lock")
        .click();
    harness.run();
    save_render(
        harness,
        output_dir,
        &format!("vault-auto-lock-{theme_name}"),
    );
    harness
        .get_by_role_and_label(Role::Button, "Recovery key")
        .click();
    harness.run();
    harness.get_by_label("Current password").focus();
    harness.run();
    harness
        .get_by_label("Current password")
        .type_text("sample vault password");
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Create new recovery key")
        .click();
    wait_for_label(harness, "Save your new recovery key");
    save_render(harness, output_dir, &format!("vault-new-key-{theme_name}"));
    harness
        .get_by_role_and_label(Role::Button, "Cancel")
        .scroll_to_me();
    harness.run();
    save_render(
        harness,
        output_dir,
        &format!("vault-new-key-lower-{theme_name}"),
    );
    harness
        .get_by_role_and_label(Role::Button, "Cancel")
        .click();
    harness.run();
}

/// Steps the app until `label` shows, for screens that wait on background work.
fn wait_for_label(harness: &mut Harness<'_, OxbenchApp>, label: &str) {
    for _ in 0..400 {
        harness.step();
        if harness.query_by_label(label).is_some() {
            harness.run();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("{label} never showed");
}

fn save_render(harness: &mut Harness<'_, OxbenchApp>, output_dir: &str, name: &str) {
    let image = harness.render().unwrap();
    image.save(format!("{output_dir}/{name}.png")).unwrap();
}

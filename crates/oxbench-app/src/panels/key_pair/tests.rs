//! Drives the Key Pair Generator headlessly.

use crate::backend::keypair::KeyAlgorithm;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use super::{KeyFormat, KeyPairGenerator};
use crate::backend::tasks::step_until;
use crate::panels::tool::Tool;
use crate::style::install_style;

fn open_generator() -> Harness<'static, KeyPairGenerator> {
    let mut harness = Harness::builder()
        .with_context_setup(install_style)
        .with_size(egui::vec2(1200.0, 900.0))
        .build_ui_state(
            |ui, generator: &mut KeyPairGenerator| generator.ui(ui),
            KeyPairGenerator::default(),
        );
    harness.step();
    step_until(&mut harness, |generator| generator.key_pair().is_some());
    harness
}

fn click_generate(harness: &mut Harness<'static, KeyPairGenerator>) {
    harness
        .get_all_by_role(egui::accesskit::Role::Button)
        .find(|node| {
            node.accesskit_node()
                .label()
                .is_some_and(|label| label.ends_with("Generate key pair"))
        })
        .unwrap_or_else(|| panic!("no Generate button"))
        .click();
    harness.step();
}

/// Text boxes don't expose their contents to queries, so this reads what the pane shows.
fn shown_private_key(harness: &Harness<'static, KeyPairGenerator>) -> String {
    let generator = harness.state();
    let key_pair = generator.key_pair().unwrap();
    match generator.key_format {
        KeyFormat::OpenSsh => key_pair.private_openssh.clone(),
        KeyFormat::Pem => key_pair.private_pem.clone(),
    }
}

#[test]
fn opens_with_an_ed25519_key() {
    let harness = open_generator();
    let key_pair = harness.state().key_pair().unwrap();
    assert_eq!(key_pair.algorithm, KeyAlgorithm::Ed25519);
    assert!(key_pair.public_openssh.starts_with("ssh-ed25519 "));
    harness.get_by_label(&key_pair.fingerprint);
    assert!(shown_private_key(&harness).starts_with("-----BEGIN OPENSSH PRIVATE KEY-----"));
}

#[test]
fn generates_the_chosen_algorithm_with_the_comment() {
    let mut harness = open_generator();
    {
        let generator = harness.state_mut();
        generator.algorithm = KeyAlgorithm::EcdsaP256;
        "me@laptop".clone_into(&mut generator.comment);
    }
    harness.run();
    click_generate(&mut harness);
    step_until(&mut harness, |generator| {
        generator
            .key_pair()
            .is_some_and(|key_pair| key_pair.algorithm == KeyAlgorithm::EcdsaP256)
    });
    let public_key = harness.state().key_pair().unwrap().public_openssh.clone();
    assert!(public_key.starts_with("ecdsa-sha2-nistp256 "));
    assert!(public_key.ends_with(" me@laptop"));
}

#[test]
fn the_private_key_switches_between_formats() {
    let mut harness = open_generator();
    harness
        .get_by_role_and_label(egui::accesskit::Role::ComboBox, "Format")
        .click();
    harness.run();
    harness.get_by_label("PEM (PKCS #8 and SPKI)").click();
    harness.run();
    assert_eq!(harness.state().key_format, KeyFormat::Pem);
    assert!(shown_private_key(&harness).starts_with("-----BEGIN PRIVATE KEY-----"));
}

#[test]
fn the_algorithm_tabs_pick_a_family_and_its_default() {
    let mut harness = open_generator();
    harness.get_by_label("RSA").click();
    harness.run();
    assert_eq!(harness.state().algorithm, KeyAlgorithm::Rsa3072);
    harness.get_by_label("EC").click();
    harness.run();
    assert_eq!(harness.state().algorithm, KeyAlgorithm::EcdsaP256);
    harness.get_by_label("Keep secret");
    harness.get_by_label("Safe to share");
}

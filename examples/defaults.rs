fn main() {
    println!(
        "{}",
        serde_json::to_string(&exavier::prefs::Preferences::default()).unwrap()
    );
}

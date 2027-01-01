//! A fault inside the program. In a program of its own, for what is asked of a fault holds for all of it.

/// What the player can send us has to say where it was, and nothing of the folders in which the program was built.
#[test]
fn a_fault_inside_says_where_it_was() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(fnvps2::keep_words));
    let line = line!() + 1;
    let told = fnvps2::guarded(|| Err(format!("{}", [1, 2].iter().position(|&n| n == 3).expect("a level has triangles")))).unwrap_err();
    let again = fnvps2::guarded(|| std::thread::spawn(|| panic!("{}:\\somewhere\\{}\nmore", "N", 7)).join().map_err(|p| std::panic::resume_unwind(p))).unwrap_err();
    std::panic::set_hook(before);
    assert!(told.starts_with("Something went wrong inside fnvps2") && told.ends_with(&format!("\nPlease copy this into it: fault.rs:{line}: a level has triangles")), "{told}");
    assert!(again.contains("a level has triangles; fault.rs:") && !again.contains("more"), "{again}");
    assert_eq!(fnvps2::guarded(|| Err("no game".into())), Err("no game".into()), "what is no fault is said as it is");
}

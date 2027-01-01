fn main() {
    let story = "../../../runtime/story";
    println!("cargo:rerun-if-changed={story}");
    println!("cargo:rerun-if-changed=src/shim.cpp");
    let mut files: Vec<_> = std::fs::read_dir(story).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "cpp")).collect();
    files.sort();
    cc::Build::new()
        .cpp(true)
        .std("c++20")
        .include(story)
        .files(files)
        .file("src/shim.cpp")
        .warnings(true)
        .extra_warnings(true)
        .warnings_into_errors(true)
        .compile("story");
}

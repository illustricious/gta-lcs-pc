//! Translates and compiles every captured shader pair. The captures hold game content and are not in git:
//! point LCS_SHADERS at a folder of sh000.glsl, sh001.glsl, ... (vertex, fragment, vertex, ...).
use objc2_foundation::NSString;
use objc2_metal::{MTLCreateSystemDefaultDevice, MTLDevice};

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {}

#[test]
fn captured_shaders_compile() {
    let Ok(dir) = std::env::var("LCS_SHADERS") else { return };
    let device = MTLCreateSystemDefaultDevice().expect("no Metal device");
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    let mut failed = Vec::new();
    for pair in files.chunks(2) {
        let read = |i: usize| std::fs::read_to_string(&pair[i]).unwrap();
        let program = match lcs_metal::glsl::link(&read(0), &read(1), &Default::default()) {
            Ok(p) => p,
            Err(e) => { failed.push(format!("{:?}: {e}", pair[0])); continue; }
        };
        for (i, src) in [&program.vertex, &program.fragment].into_iter().enumerate() {
            if let Err(e) = device.newLibraryWithSource_options_error(&NSString::from_str(src), None) {
                failed.push(format!("{:?}: {}", pair[i], e.localizedDescription()));
            }
        }
    }
    for f in failed.iter().take(3) { eprintln!("{f}"); }
    assert!(failed.is_empty(), "{} of {} shaders failed", failed.len(), files.len());
}

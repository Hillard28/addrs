//! With the `libpostal` feature, adds libpostal's library folder to the
//! link search path: `LIBPOSTAL_LIB_DIR`, or `/usr/local/lib` where a
//! source build installs it. pkg-config is not used. Without the feature,
//! does nothing.

#![forbid(unsafe_code)]

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=LIBPOSTAL_LIB_DIR");
    if std::env::var_os("CARGO_FEATURE_LIBPOSTAL").is_some() {
        let dir =
            std::env::var("LIBPOSTAL_LIB_DIR").unwrap_or_else(|_| "/usr/local/lib".to_owned());
        println!("cargo::rustc-link-search=native={dir}");
    }
}

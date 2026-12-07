fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.contains("android") {
        if let Ok(api_libdir) = std::env::var("SONEX_ANDROID_API_LIBDIR") {
            println!("cargo:rustc-link-search=native={api_libdir}");
        }
        if let Ok(cxx_libdir) = std::env::var("SONEX_ANDROID_CXX_LIBDIR") {
            println!("cargo:rustc-link-search=native={cxx_libdir}");
        }
        println!("cargo:rustc-link-lib=dylib=c++_shared");
    }
}

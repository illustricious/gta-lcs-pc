//! `change!`: a port that may write guest memory. `|a|` (the registers on entry) names the ranges that are compared
//! with the original under LCS_RS_VERIFY=1, `|c|` is the port itself.

macro_rules! change {
    ($name:ident, $orig:ident, $ret:ident, |$a:ident| [$($region:expr),*], |$c:ident| $body:block) => {
        extern "C" {
            fn $orig(c: *mut $crate::cpu::Cpu);
        }
        #[no_mangle]
        #[allow(unused_variables)]
        pub unsafe extern "C" fn $name(c: *mut $crate::cpu::Cpu) {
            let $a: $crate::cpu::Cpu = *c;
            let regions: &[(u64, usize)] = &[$($region),*];
            $crate::verify::port_regions(c, $orig, $crate::verify::Ret::$ret, regions, |$c| unsafe { $body });
        }
    };
}

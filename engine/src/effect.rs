//! `effect!`: a port of a function that calls other functions. It has no shadow run under LCS_RS_VERIFY=1 (the calls
//! would happen twice); game/porttest.c runs it next to the original with the callees replaced by recorders.
//! `|c, a|`: `c` is the guest CPU, `a` the registers on entry.

macro_rules! effect {
    ($name:ident, |$c:ident, $a:ident| $body:block) => {
        #[no_mangle]
        #[allow(unused_variables, unused_mut)]
        pub unsafe extern "C" fn $name($c: *mut $crate::cpu::Cpu) {
            let $a: $crate::cpu::Cpu = *$c;
            $body
        }
    };
}

use compiler_core::interpreter;
use compiler_dsl::Input;
use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::quote;
use syn::{Error, parse_macro_input};

/// Evaluates a mini-compiler program and returns its print outputs as a `Vec<i64>`.
///
/// ```
/// use compiler_macro::compute;
///
/// assert_eq!(compute! {
///     let a = 2 + 3 * 4;
///     let a = (a + 1) * -2;
///     print(a);
///     print(9223372036854775807 + 1);
/// }, vec![-30, i64::MIN]);
/// assert_eq!(compute! {
///     print(2 + 15 / 4 * 3);
///     print(-7 / 2);
///     print(-9223372036854775808 / -1);
/// }, vec![11, -3, i64::MIN]);
/// assert!(compute! {}.is_empty());
/// ```
///
/// ```compile_fail
/// use compiler_macro::compute;
///
/// compute! { let a = a + 1; print(a); };
/// ```
///
/// ```compile_fail
/// use compiler_macro::compute;
///
/// compute! { print(1 / (1 / 2)); };
/// ```
#[proc_macro]
pub fn compute(tokens: TokenStream) -> TokenStream {
    let input = parse_macro_input!(tokens as Input);
    match evaluate(input) {
        Ok(outputs) => quote!({
            let outputs: ::std::vec::Vec<i64> = ::std::vec![#(#outputs),*];
            outputs
        })
        .into(),
        Err(error) => error.into_compile_error().into(),
    }
}

fn evaluate(input: Input) -> syn::Result<Vec<i64>> {
    let compiler_error = |message| Error::new(Span::call_site(), message);
    let ir = input.into_ir().map_err(compiler_error)?;
    interpreter::execute(&ir).map_err(compiler_error)
}

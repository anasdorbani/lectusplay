//! `#[frb(...)]` tells the bridge of the app how to pass something on. Home has the same files without a bridge, so here it does nothing.
use proc_macro::TokenStream;

#[proc_macro_attribute]
pub fn frb(_: TokenStream, item: TokenStream) -> TokenStream {
    item
}

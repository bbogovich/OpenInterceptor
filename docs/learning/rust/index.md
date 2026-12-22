# Learn Rust with this codebase

This section teaches the Rust you need to **fully understand OpenInterceptor**, using examples
from its own modules. It assumes you can program in another language (C, C++, C#, Python, Java…)
but not that you know Rust.

Read in order; each page builds on the previous one.

| Page | You will be able to read… |
|---|---|
| [Ownership and borrowing](ownership.md) | Who owns the World, the meshes, the textures; why `&` and `&mut` matter; interior mutability with `Cell` (`ObjectContext`, `CampaignHost`); `Arc::make_mut`; copying a reference out of `self` to end a borrow (the script `Vm`) |
| [Lifetimes and borrowed bytes](lifetimes.md) | The format readers, which parse a DLL without copying it; naming lifetimes on a returned iterator (`rules::of`) |
| [Structs, enums and pattern matching](types.md) | `Ship`, `Action`, `View`, `FormatError` and every `match`; enum decisions (`Tow`); `const fn` tables (`ACTIONS`) and a `const` block computing one (`SIZES`, Smacker); recursive enums and a recursive-descent parser (`script::Expr`); enum size and `clippy::large_enum_variant` (`Pilot`) |
| [Traits and generics](traits.md) | `Default`, `Debug`, `From`, `Iterator`, macroquad's `Camera`; a supertrait (`trait Host: Context`) |
| [Error handling](errors.md) | `Result`, `?`, per-layer error enums; why bad data never panics; an error that stops an interpreter (`OutOfBudget`) |
| [Modules and visibility](modules.md) | The `src/` tree, `mod`, `pub`, `pub(crate)` |
| [Iterators and closures](iterators.md) | Rule merging, polygon triangulation, target selection; returning `impl Iterator` (`pack::needs`) |
| [Collections](collections.md) | `Vec`, `HashMap`, when to use which; one value stack with frames by index; fixed arrays instead of `Vec` |
| [FFI, `repr(C)` and `unsafe`](ffi-unsafe.md) | The macOS gamepad shim |
| [Macros](macros.md) | `macro_rules!`: one table that writes fields, defaults, reader and schema |
| [Platforms with `cfg`](cfg.md) | macOS / Linux / other code paths |
| [Testing in Rust](testing.md) | `#[test]`, `#[cfg(test)]`, unit vs integration tests |
| [Cargo](cargo.md) | `Cargo.toml`, profiles, `Cargo.lock`, pinned versions, `build.rs` |
| [Async and the macroquad loop](async-loop.md) | `macroquad::Window::from_config`, `next_frame().await`, the fixed-timestep accumulator; an async open and a sync play (`VideoPlayer`), and a decoder rebuilt rather than stored beside the bytes it borrows |
| [Immediate-mode UI](immediate-mode-ui.md) | The strategy screen's widgets: buttons as function calls instead of objects with callbacks, actions returned as `Copy` values and applied after drawing, persistent state as plain data (`ListView`), `Input::default()` to block input under a prompt, a measuring closure passed as `&dyn Fn` for testing |

Further reading: *The Rust Programming Language* (the "Book", free at doc.rust-lang.org/book)
covers each topic in depth; *Rust by Example* has runnable snippets.

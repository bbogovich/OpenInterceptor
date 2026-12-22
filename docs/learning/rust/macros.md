# Macros: `macro_rules!`

A macro works on source code before the compiler checks it: you write one line, and the compiler sees the
code the macro made of it. `println!` and `vec!` are macros; the `!` tells you so. Write one of your own when
several pieces of code must repeat the same list and a function cannot help, for instance because the list
names struct fields.

## `src/content/tuning.rs`

About thirty small numbers can be changed by a pack. Each needs a field, a default, a line that reads it and a
line in the schema. The table is written once:

```rust
tuning! {
    /// `flight.physics`: how craft move and touch.
    PhysicsTuning {
        landing_speed: 25.0, NUM, "a faster touchdown than this is a crash, m/s (25)";
    }
}
```

and the macro turns each row into all four. Shortened:

```rust
macro_rules! tuning {
    ($name:ident { $($field:ident: $default:expr, $unit:expr, $doc:literal;)* }) => {
        pub struct $name { $(#[doc = $doc] pub $field: f32,)* }

        impl Default for $name {
            fn default() -> Self {
                $name { $($field: $default,)* }
            }
        }
    };
}
```

- The part before `=>` is a **pattern** for the source text: `ident` matches a name, `expr` an expression,
  `literal` a string or number.
- `$( … )*` matches any number of rows, and in the output writes its contents once per row.
- `stringify!($field)` gives the name as text; `parse` uses it as the YAML key, so key and field cannot differ.

`src/content/words.rs` does the same for texts.

## When not to

A macro is harder to read than a function and its errors are harder to follow. If a function, a generic or a
plain table of data can do it, use that. Here the four lists had to agree and a function cannot create fields.

# Jitter Interpreter - TODO

## Data Types

- [ ] **String type** - Add `ExprValue::String` for string literals and operations
- [ ] **Array/List type** - Array literals `[1, 2, 3]` and indexing `arr[0]`
- [ ] **None/Null type** - Represent absence of a value for optional fields
- [ ] **Type coercion** - Allow mixed type operations like `1 + 2.0` (Integer + Float)

## Operators

- [ ] **Logical operators** - `&&` (and), `||` (or) for booleans
- [ ] **Modulo operator** - `%` for remainder
- [ ] **String concatenation** - `+` operator for strings
- [ ] **Comparison for other types** - Equality/comparison for bools, strings, etc.

## Control Flow

- [ ] **For loops** - `for i in 0..10` or `for x in collection`
- [ ] **Continue statement** - `continue` to skip to next loop iteration
- [ ] **Match/Switch** - Pattern matching expressions

## Functions

- [ ] **Closures** - Capture variables from defining scope
- [ ] **Default arguments** - `fn foo(x, y = 10)`
- [ ] **Variadic arguments** - `fn print(...args)`

## Objects/Structs

- [ ] **Methods on structs** - `impl` blocks for defining methods
- [ ] **Self/this reference** - Allow methods to reference their receiver
- [ ] **Field assignment** - `obj.x = 5` for mutating object fields

## Other

- [ ] **Imports/Modules** - Split code across files
- [ ] **Error handling** - try/catch or Result-like error handling
- [ ] **Comments** - `//` line comments and `/* */` block comments (if not already supported)
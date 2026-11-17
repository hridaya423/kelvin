# libeval stream

Branch `t3/port-libeval-expressions`. Owns `crates/engine/src/libeval/`.
Build: `CARGO_TARGET_DIR=D:/kelvin/target-libeval cargo test -p kelvin-engine libeval -- --nocapture`.

## Files

| File | Port of |
| --- | --- |
| `units.rs` | `common/eda_units.cpp`, `string_utils.cpp` (`WildCompareString`, `UIDouble2Str`), `PCBEXPR_UNIT_RESOLVER`, `PCBEXPR_UNITLESS_RESOLVER` |
| `value.rs` | `VALUE` |
| `vm.rs` | `CONTEXT`, `UOP`, `UCODE`, `VAR_REF`, opcodes |
| `compiler.rs` | tokenizer, lexer, `grammar.lemon` (hand-written parser), `Compile` |
| `codegen.rs` | `generateUCode` |
| `numeric.rs` | `NUMERIC_EVALUATOR` and its `grammar.lemon` |
| `dsn.rs` | `DSNLEXER::NextTok` (KiCad mode, string source), `drc_rules.keywords` |
| `drc_rule.rs` | `DRC_RULE`, `DRC_CONSTRAINT`, `MINOPTMAX`, `DRC_RULE_CONDITION`, `PCBEXPR_EVALUATOR::Evaluate`, `SEVERITY` |
| `drc_rules_parser.rs` | `DRC_RULES_PARSER` |
| `layers.rs` | `PCB_LAYER_ID`, `LSET::Name`, the layer masks the rule parser needs |

## Public API

```rust
// Expression compiler
let mut compiler: Compiler<E> = Compiler::new(Box::new(PcbUnitResolver));   // or NoUnits, PcbUnitlessResolver
compiler.set_error_callback(Box::new(|message, offset| { .. }));            // optional
let mut ucode = Ucode::new(Box::new(my_resolver));
let mut preflight = Context::new(env);
let ok = compiler.compile("A.Width > 1mm", &mut ucode, &mut preflight);       // false: lexer or parser error
compiler.error()                                                            // ErrorStatus { pending_error, stage, message, src_pos }
let value: Rc<Value> = ucode.run(&mut Context::new(env));                    // value.as_double(), .as_string(), .var_type()

// Numeric input fields
let mut eval = NumericEvaluator::new(EdaUnits::Mm);
eval.process("1 + 10mm + 1\"");  eval.is_valid();  eval.result();           // "37.4"

// Custom rules
let rules = DrcRulesParser::new(text, "file name", &host).parse(Some(&reporter))?; // reporter mode: errors go to the reporter
let rules = DrcRulesParser::new(text, "file name", &host).parse(None)?;            // first error is returned as DsnParseError
```

`E` is the caller's per-evaluation state (the part of `PCBEXPR_CONTEXT` beyond the stack). `Context<E>` exposes it as `ctx.env`.

## Resolver interface

The two extension points of `UCODE`, plus the preflight environment:

```rust
pub trait Resolver<E> {
    fn create_var_ref(&mut self, var: &str, field: &str) -> Option<Box<dyn VarRef<E>>>;   // UCODE::CreateVarRef
    fn create_func_call(&mut self, name: &str) -> Option<FuncCall<E>>;                    // UCODE::CreateFuncCall
}
pub trait VarRef<E> { fn var_type(&self) -> VarType; fn get_value(&self, ctx: &mut Context<E>) -> Value; }
pub type FuncCall<E> = Rc<dyn Fn(&mut Context<E>, Option<&dyn VarRef<E>>)>;   // pops its arguments, pushes one result
pub trait ExprHost<E> { fn resolver(&self) -> Box<dyn Resolver<E>>; fn preflight_env(&self) -> E; }
```

Contract, as in KiCad:

- `create_var_ref` returning `None` reports "Unrecognized item"; a ref of type `VarType::ParseError` reports "Unrecognized property".
- `create_func_call` returning `None` reports "Unrecognized function". At compile time the compiler calls each function once with the literal arguments pushed as strings (the preflight) and pops the result. Errors the function reports through `ctx.report_error` become compile errors at the argument position.
- Arguments are pushed in reverse order, so the function pops its first argument first.
- `Value::set_deferred_f64` / `set_deferred_string` keep lazy evaluation.
- `ExprHost` is what the DRC parser needs to compile conditions (`PCBEXPR_UCODE` plus `PCBEXPR_CONTEXT(0, F_Cu)`).

The later board task implements `Resolver` (A, B, L, `AB`, null, `NetClass`, `ComponentClass`, `NetName`, `Type`, property lookup, the 28 built-in functions in `pcbexpr_functions.cpp`) and the context fields (items, constraint, layer).

## Decisions

- **Parser.** Lemon's LALR tables are replaced by a precedence-climbing parser. It follows Lemon's conflict resolution: higher precedence shifts, lower reduces, equal reduces for `%left`, shifts for `%right`, and is a syntax error for `%nonassoc`. Levels, low to high: `,` < `&&` < `||` < comparisons < `!` < `+ -` < `* /` < `.`. Note `||` binds tighter than `&&` in KiCad. `;` is a token with no rule, so it is always a syntax error.
- **Source positions.** KiCad stamps each tree node with the lexer position at the moment Lemon reduces it. That moment depends on the automaton: rules that end in a terminal with no other action (string, `value unit`, `( expr )`, function call) reduce when the last token is shifted; all other rules reduce when the next token arrives. The parser reproduces both timings. The lexer position is the end of the previous token, before whitespace.
- **Code generation errors** do not make `compile` return false (as in KiCad); they set the error status and call the callback.
- **Throwing.** KiCad's C++ exceptions have no equivalent. `DRC_RULES_PARSER` without a reporter returns `Err(DsnParseError)`. Errors raised inside `parseValueWithUnits` keep the first error and return it after the compile.
- **Locale.** The decimal separator is `.` (the C locale), as in KiCad's tests.
- **Layer names** in `(layer ...)` match with `*` and `?`, case-sensitive, over names for ids 0..127 as `LSET::Name` produces them (including `In31.Cu`..`In62.Cu`).

## Known deviations

- A `Compiler` that has reported an error keeps `pending_error` and is not meant for reuse (KiCad behaves the same: the flag is never cleared, so the next `Compile` fails). Make a new `Compiler` per expression.
- Lemon's parse stack depth limit (100) is not modelled; deep nesting parses.
- `Run`'s `try/catch(...)` around functions is not modelled (Rust functions do not throw).
- Unrecognized-character messages show the low byte of a non-ASCII character, as the C++ `(char)` cast does.
- Property validation (`Unrecognized property`) depends on the board property manager; the test host accepts any property on `A`, `B`, `AB`, `L`.

## Tests

## Evidence

`cargo test -p kelvin-engine libeval`: 19 passed, 0 failed (2026-11-17).

KiCad test cases ported with values, all passing: 55.

- `test_libeval_compiler.cpp` `SimpleExpressions`: 19 of 19.
- `test_numeric_evaluator.cpp`: `Basic` 1, `SetVar` 1, `Results` 20 cases, `UnicodeDegree` 1, `ResultsInvalid` 13 cases: 36 of 36.
- Not ported with values (need a board): `IntrospectedProperties` 11 and `RenamedProperties` 6, so 17. 13 of those expressions compile with the test host (`board_expressions_of_the_kicad_tests_compile`); the compile return value is all KiCad's test checks for the 11 introspection expressions, and `A.Netclass + 1.0` reports "Missing units" through the error status while `Compile` still returns true, as in KiCad.

Extra pins, written from the C++ source and not from an oracle (no tool evaluates expressions): error positions (`error_positions_follow_the_lexer_position_before_whitespace`), `||` binding tighter than `&&`, empty expression is true, string comparison rules, DRC parser errors and values.

Corpus, `.kicad_dru` files, reporter mode and throwing mode both:

- `demos` and `qa/data`: 54 of 54 parse with no error.
- `qa/tools/drc_proto/test_cases`: 2 more files that the stated corpus does not name; both fail, correctly. `basic_clearance/board.kicad_dru` uses the function `onlayer`, which KiCad 10 does not register ("Unrecognized function 'onlayer'", 5:58). `basic_edge_clearance/board.kicad_dru` uses 6 constraint names that do not exist (`silk_pad_clearance`, `silk_silk_clearance`, `diff_pair_width`, `diff_pair_via_gap`, `diff_pair_matched_length`, `max_skew`): "Unrecognized item", lines 7 to 16. They are prototype inputs.

No file in the corpus is one that KiCad's tests expect to fail, so there is no expected-failure position to match.

Rule examples in `panel_setup_rules_help_*.md` (each `(rule ...)` in an indented code block, parsed with `(version 1)` in front): 31 of 34 parse. The three failures are errors in the help text, and KiCad reports the same:

1. `help_1clauses.md`: `(rule <rule_name> <rule_clause> ...)` is a syntax template, not a rule.
2. `help_9more_examples.md` `front_mechanical_board_edge_clearance`: `(layer "F.Courtyard")`. The layer is named `F.CrtYd`. "Unrecognized layer 'F.Courtyard'." at 3:13.
3. `help_9more_examples.md` `no mask expansion on vias`: `(condition "A.type == via")`. `via` is not quoted, so it is an item name. "Unrecognized item 'via'" at 4:27.

The test host accepts any property on `A`, `B`, `AB`, `L`, so a bad property name is not detected here (see Known deviations).

## What remains

- The board resolver (task above): property lookup, the 28 built-in functions, `PCBEXPR_CONTEXT`, value tests for the 17 board-dependent KiCad cases, `DRC_RULE_CONDITION::EvaluateFor` (item setup and the commutative second run).
- `DRC_RULE_CONDITION::HasGeometryDependentFunctions` needs a hook on the resolver; add it with the board resolver.
- Per-function preflight messages (for example a missing argument to `hasNetclass()`) live in `pcbexpr_functions.cpp` and come with the board task.

## Board-dependent KiCad tests, left for the board resolver task

From `qa/tests/pcbnew/test_libeval_compiler.cpp`:

- `IntrospectedProperties`: 11 expressions on two `PCB_TRACK` items:
  `A.type == 'Pad' && B.type == 'Pad' && (A.existsOnLayer('F.Cu'))` (0), `A.Width > B.Width` (0), `A.Width + B.Width` (30 mil), `A.Netclass` ("HV_LINE"), the three-way netclass comparison (1), `A.Netclass + 1.0` (1), `A.hasNetclass('HV_LINE')` (1), `A.hasNetclass('HV_*')` (1), the two track/layer comparisons (1), `A.type == 'Via' && A.isMicroVia()` (0).
- `RenamedProperties`: 6 expressions (`A.Origin_X == 1mm`, `A.Origin_Y == 2mm`, `A.Origin_X != A.End_X`, `A.origin_y != A.End_Y`, `A.Start_X == 1mm`, `A.Start_Y == 2mm`).

The introspection expressions compile with the test host (compile-only check is in `tests_drc.rs`).

The DRC QA tests under `qa/tests/pcbnew/drc/` run whole boards and belong to the engine task.

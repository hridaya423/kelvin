// Port of KiCad 10.0.8 common/libeval_compiler/libeval_compiler.cpp (prepareTree, squashParamList, COMPILER::generateUCode).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::compiler::{
    CompilationStage, Compiler, TR_ARG_LIST, TR_IDENTIFIER, TR_NULL, TR_NUMBER, TR_STRING, TR_STRUCT_REF, TR_UNIT,
};
use super::units::{EdaUnits, double_value_from_string};
use super::value::{Value, VarType};
use super::vm::{
    Context, EnvFamily, TR_OP_BOOL_AND, TR_OP_BOOL_OR, TR_OP_FUNC_CALL, TR_OP_JNZ, TR_OP_JZ, TR_OP_METHOD_CALL, TR_UOP_PUSH_VALUE,
    TR_UOP_PUSH_VAR, Ucode, Uop,
};

impl<F: EnvFamily> Compiler<F> {
    fn text_of(&self, node: usize) -> String {
        self.nodes[node].text.clone().unwrap_or_default()
    }

    fn prepare_tree(&mut self, root: usize) {
        let mut pending = vec![root];
        while let Some(node) = pending.pop() {
            self.nodes[node].is_visited = false;
            pending.extend(self.nodes[node].leaf.into_iter().flatten());
        }
    }

    fn squash_param_list(&self, root: Option<usize>) -> Vec<usize> {
        let Some(root) = root else { return Vec::new() };
        let mut args = Vec::new();

        let op = self.nodes[root].op;
        if op != TR_ARG_LIST && op != TR_NULL {
            args.push(root);
        } else {
            let mut n = Some(root);
            loop {
                let current = n.expect("loop runs on a node");
                if let Some(right) = self.nodes[current].leaf[1] {
                    args.push(right);
                }
                n = self.nodes[current].leaf[0];
                match n {
                    Some(next) if self.nodes[next].op == TR_ARG_LIST => continue,
                    _ => break,
                }
            }
            if let Some(last) = n {
                args.push(last);
            }
        }

        args.reverse();
        args
    }

    fn set_value_uop(&mut self, node: usize, value: f64, units: EdaUnits) {
        let mut val = Value::from_f64(value);
        val.set_units(units);
        self.nodes[node].uop = Some(Uop::with_value(TR_UOP_PUSH_VALUE, val));
    }
}

impl<F: EnvFamily> Compiler<F> {
    pub(super) fn generate_ucode(&mut self, code: &mut Ucode<F>, preflight: &mut Context<'_, F>) -> bool {
        let mut stack: Vec<usize> = Vec::new();
        let mut numeric_value_count = 0;
        let mut missing_units_msg = String::new();
        let mut missing_units_src_pos = 0;
        let mut sc_jumps: HashMap<usize, usize> = HashMap::new();

        let Some(root) = self.tree else {
            code.add_op(Uop::with_value(TR_UOP_PUSH_VALUE, Value::from_f64(1.0)));
            return true;
        };

        self.prepare_tree(root);
        stack.push(root);

        while let Some(&node) = stack.last() {
            match self.nodes[node].op {
                TR_OP_FUNC_CALL => {
                    if self.nodes[node].uop.is_none() {
                        let pos = self.nodes[node].src_pos;
                        self.report_error(CompilationStage::Codegen, "Unknown parent of function parameters", Some(pos));
                        self.set_value_uop(node, 0.0, EdaUnits::Unscaled);
                    }
                    self.nodes[node].is_terminal = true;
                }

                TR_STRUCT_REF => {
                    let object = self.nodes[node].leaf[0].expect("struct ref has an object");
                    let field = self.nodes[node].leaf[1].expect("struct ref has a field");

                    if self.nodes[object].op != TR_IDENTIFIER {
                        let mut pos = self.nodes[object].src_pos;
                        if self.nodes[object].text.is_some() {
                            pos -= self.text_of(object).chars().count() as i32;
                        }
                        self.report_error(CompilationStage::Codegen, "Unknown parent of property", Some(pos));
                        self.nodes[object].is_visited = true;
                        self.nodes[field].is_visited = true;
                        self.set_value_uop(node, 0.0, EdaUnits::Unscaled);
                        self.nodes[node].is_terminal = true;
                    } else {
                        match self.nodes[field].op {
                            TR_IDENTIFIER => {
                                let item_name = self.text_of(object);
                                let prop_name = self.text_of(field);
                                let vref = code.create_var_ref(&item_name, &prop_name);

                                match &vref {
                                    None => {
                                        let pos = self.nodes[object].src_pos - item_name.chars().count() as i32;
                                        self.report_error(CompilationStage::Codegen, &format!("Unrecognized item '{item_name}'"), Some(pos));
                                    }
                                    Some(v) if v.var_type() == VarType::ParseError => {
                                        let pos = self.nodes[field].src_pos - prop_name.chars().count() as i32;
                                        self.report_error(CompilationStage::Codegen, &format!("Unrecognized property '{prop_name}'"), Some(pos));
                                    }
                                    Some(_) => {}
                                }

                                self.nodes[object].is_visited = true;
                                self.nodes[field].is_visited = true;
                                self.nodes[node].uop = Some(Uop::with_ref(TR_UOP_PUSH_VAR, vref));
                                self.nodes[node].is_terminal = true;
                            }

                            TR_OP_FUNC_CALL => {
                                let item_name = self.text_of(object);
                                let vref = code.create_var_ref(&item_name, "");

                                if vref.is_none() {
                                    let pos = self.nodes[object].src_pos - item_name.chars().count() as i32;
                                    self.report_error(CompilationStage::Codegen, &format!("Unrecognized item '{item_name}'"), Some(pos));
                                }

                                let callee = self.nodes[field].leaf[0].expect("call has a callee");
                                let args_node = self.nodes[field].leaf[1].expect("call has arguments");
                                let function_name = self.text_of(callee);
                                let func = code.create_func_call(&function_name);
                                let params = self.squash_param_list(Some(args_node));

                                if func.is_none() {
                                    let pos = self.nodes[object].src_pos + 1;
                                    self.report_error(CompilationStage::Codegen, &format!("Unrecognized function '{function_name}'"), Some(pos));
                                }

                                if let Some(func) = &func {
                                    for &param_node in &params {
                                        let mut param = Value::undefined();
                                        param.set_string(&self.text_of(param_node));
                                        preflight.push(Arc::new(param));
                                    }

                                    let sink: Arc<Mutex<Vec<String>>> = Arc::default();
                                    let writer = sink.clone();
                                    preflight.set_error_callback(Box::new(move |message, _| writer.lock().expect("the lock is not poisoned").push(message.to_string())));

                                    func(preflight, vref.as_deref());
                                    preflight.pop();

                                    let loc = self.nodes[args_node].src_pos;
                                    for message in std::mem::take(&mut *sink.lock().expect("the lock is not poisoned")) {
                                        self.report_error(CompilationStage::Codegen, &message, Some(loc - 1));
                                    }
                                }

                                self.nodes[object].is_visited = true;
                                self.nodes[field].is_visited = true;
                                self.nodes[callee].is_visited = true;
                                self.nodes[args_node].is_visited = true;

                                stack.pop();
                                stack.push(field);
                                stack.extend(params);

                                self.nodes[field].uop = Some(Uop::with_func(TR_OP_METHOD_CALL, func, vref));
                                self.nodes[node].is_terminal = false;
                            }

                            _ => {
                                let item_name = self.text_of(object);
                                let prop_name = self.text_of(field);
                                let vref = code.create_var_ref(&item_name, &prop_name);

                                if vref.is_none() {
                                    let pos = self.nodes[object].src_pos - item_name.chars().count() as i32;
                                    self.report_error(CompilationStage::Codegen, &format!("Unrecognized item '{item_name}'"), Some(pos));
                                }

                                let pos = self.nodes[object].src_pos + 1;
                                self.report_error(CompilationStage::Codegen, &format!("Unrecognized property '{prop_name}'"), Some(pos));

                                self.nodes[object].is_visited = true;
                                self.nodes[field].is_visited = true;
                                self.set_value_uop(node, 0.0, EdaUnits::Unscaled);
                                self.nodes[node].is_terminal = true;
                            }
                        }
                    }
                }

                TR_NUMBER => {
                    let son = self.nodes[node].leaf[0];
                    let mut units_type = EdaUnits::Unscaled;
                    let text = self.text_of(node);

                    let value = if self.nodes[node].text.is_none() {
                        0.0
                    } else if let Some(son) = son.filter(|&s| self.nodes[s].op == TR_UNIT) {
                        if self.unit_resolver.supported_units().is_empty() {
                            let pos = self.nodes[node].src_pos;
                            self.report_error(CompilationStage::Codegen, &format!("Unexpected units for '{text}'"), Some(pos));
                        }
                        let units = self.nodes[son].idx;
                        units_type = self.unit_resolver.supported_units_types().get(units as usize).copied().unwrap_or(EdaUnits::Unscaled);
                        let value = self.unit_resolver.convert(&text, units);
                        self.nodes[son].is_visited = true;
                        value
                    } else {
                        let message = self.unit_resolver.supported_units_message();
                        if !message.is_empty() {
                            missing_units_msg = format!("Missing units for '{text}'| ({message})");
                            missing_units_src_pos = self.nodes[node].src_pos;
                        }
                        double_value_from_string(&text)
                    };

                    self.set_value_uop(node, value, units_type);
                    self.nodes[node].is_terminal = true;
                    numeric_value_count += 1;
                }

                TR_STRING => {
                    let text = self.text_of(node);
                    let is_wildcard = text.contains('?') || text.contains('*');
                    self.nodes[node].uop = Some(Uop::with_value(TR_UOP_PUSH_VALUE, Value::from_string(&text, is_wildcard)));
                    self.nodes[node].is_terminal = true;
                }

                TR_IDENTIFIER => {
                    let name = self.text_of(node);
                    let vref = code.create_var_ref(&name, "");
                    if vref.is_none() {
                        let pos = self.nodes[node].src_pos - name.chars().count() as i32;
                        self.report_error(CompilationStage::Codegen, &format!("Unrecognized item '{name}'"), Some(pos));
                    }
                    self.nodes[node].uop = Some(Uop::with_ref(TR_UOP_PUSH_VAR, vref));
                    self.nodes[node].is_terminal = true;
                }

                op => {
                    self.nodes[node].uop = Some(Uop::bare(op));
                    let [left, right] = self.nodes[node].leaf;
                    self.nodes[node].is_terminal = left.is_none_or(|l| self.nodes[l].is_visited) && right.is_none_or(|r| self.nodes[r].is_visited);
                }
            }

            if !self.nodes[node].is_terminal {
                let [left, right] = self.nodes[node].leaf;
                if let Some(left) = left.filter(|&l| !self.nodes[l].is_visited) {
                    stack.push(left);
                    self.nodes[left].is_visited = true;
                } else if let Some(right) = right.filter(|&r| !self.nodes[r].is_visited) {
                    let op = self.nodes[node].op;
                    if op == TR_OP_BOOL_AND || op == TR_OP_BOOL_OR {
                        let jump = Uop::bare(if op == TR_OP_BOOL_AND { TR_OP_JZ } else { TR_OP_JNZ });
                        code.add_op(jump);
                        code.mark_has_jumps();
                        sc_jumps.insert(node, code.ops().len() - 1);
                    }
                    stack.push(right);
                    self.nodes[right].is_visited = true;
                }
                continue;
            }

            self.nodes[node].is_visited = true;

            if let Some(uop) = self.nodes[node].uop.take() {
                code.add_op(uop);
                if let Some(&jump_index) = sc_jumps.get(&node) {
                    let target = code.size();
                    code.op_mut(jump_index).set_jump_target(target);
                }
            }

            stack.pop();
        }

        if !missing_units_msg.is_empty() && numeric_value_count == 1 {
            self.report_error(CompilationStage::Codegen, &missing_units_msg, Some(missing_units_src_pos));
        }

        true
    }
}

use std::any::Any;
use std::collections::HashMap;

use crate::contract::{Contract, FunctionKind, RecordSchema, Signature};
use crate::value::Value;

pub type HostResult = Result<Value, String>;

pub const FAILED: char = '\u{1}';

pub fn failure(problem: &dyn std::fmt::Display) -> String {
    format!("{FAILED}{problem}")
}

type PureFn = Box<dyn Fn(&[Value]) -> HostResult>;
type QueryFn = Box<dyn Fn(&dyn Any, &[Value]) -> HostResult>;
type ActionFn = Box<dyn Fn(&mut dyn Any, &[Value]) -> HostResult>;
type SnapshotFn = Box<dyn Fn(&dyn Any) -> Value>;

enum Function {
    Pure(PureFn),
    Query(QueryFn),
    Action(ActionFn),
}

pub struct Called {
    pub value: Value,
    pub changed_state: bool,
}

#[derive(Default)]
pub struct Host {
    contract: Contract,
    functions: HashMap<String, Function>,
    state: Option<Box<dyn Any>>,
    snapshot: Option<SnapshotFn>,
}

impl Host {
    pub fn new() -> Self {
        Host::default()
    }

    pub fn contract(&self) -> &Contract {
        &self.contract
    }

    pub fn set_state<S: 'static>(&mut self, record: &str, state: S, snapshot: fn(&S) -> Value) {
        self.contract.state = Some(record.to_string());
        self.state = Some(Box::new(state));
        self.snapshot = Some(Box::new(move |state| match state.downcast_ref::<S>() {
            Some(state) => snapshot(state),
            None => Value::None,
        }));
    }

    pub fn add_record(&mut self, schema: RecordSchema) {
        self.contract.records.push(schema);
    }

    pub fn add_pure(&mut self, signature: Signature, function: impl Fn(&[Value]) -> HostResult + 'static) {
        self.register(signature, FunctionKind::Pure, Function::Pure(Box::new(function)));
    }

    pub fn add_query(
        &mut self,
        signature: Signature,
        function: impl Fn(&dyn Any, &[Value]) -> HostResult + 'static,
    ) {
        self.register(
            signature,
            FunctionKind::Query,
            Function::Query(Box::new(function)),
        );
    }

    pub fn add_action(
        &mut self,
        signature: Signature,
        function: impl Fn(&mut dyn Any, &[Value]) -> HostResult + 'static,
    ) {
        self.register(
            signature,
            FunctionKind::Action,
            Function::Action(Box::new(function)),
        );
    }

    fn register(&mut self, mut signature: Signature, kind: FunctionKind, function: Function) {
        signature.kind = kind;
        self.functions.insert(signature.name.clone(), function);
        self.contract.functions.push(signature);
    }

    pub fn state_value(&self) -> Option<Value> {
        let state = self.state.as_deref()?;
        let snapshot = self.snapshot.as_ref()?;

        Some(snapshot(state))
    }

    pub fn call(&mut self, name: &str, arguments: &[Value]) -> Option<Result<Called, String>> {
        let function = self.functions.get(name)?;

        let missing_state = || format!("{name}() needs state, but this app has none");

        let outcome = match function {
            Function::Pure(function) => function(arguments).map(unchanged),
            Function::Query(function) => match self.state.as_deref() {
                Some(state) => function(state, arguments).map(unchanged),
                None => Err(missing_state()),
            },
            Function::Action(function) => match self.state.as_deref_mut() {
                Some(state) => function(state, arguments).map(changed),
                None => Err(missing_state()),
            },
        };

        Some(outcome)
    }
}

fn unchanged(value: Value) -> Called {
    Called {
        value,
        changed_state: false,
    }
}

fn changed(value: Value) -> Called {
    Called {
        value,
        changed_state: true,
    }
}

pub fn expect_arguments(name: &str, arguments: &[Value], wanted: usize) -> Result<(), String> {
    if arguments.len() == wanted {
        return Ok(());
    }

    Err(format!(
        "{name}() takes {wanted} argument{}, got {}",
        if wanted == 1 { "" } else { "s" },
        arguments.len()
    ))
}

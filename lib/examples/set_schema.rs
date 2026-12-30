use murmelbahn_lib::physical::Set;
use schemars::schema_for;

fn main() {
    let schema = schema_for!(Set);
    println!("{}", serde_json::to_string_pretty(&schema).unwrap());
}

use crate::model::{Error, Operation, Program};

pub(crate) fn validate(program: &Program) -> Result<(), Error> {
    if program.block.is_empty() {
        return Err(Error::InvalidIr("single CFG block is empty".into()));
    }
    let end_count = program
        .block
        .iter()
        .filter(|operation| matches!(operation, Operation::End))
        .count();
    if end_count != 1 || !matches!(program.block.last(), Some(Operation::End)) {
        return Err(Error::InvalidIr(
            "single CFG block must contain one final end operation".into(),
        ));
    }
    Ok(())
}

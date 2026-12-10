use sqlparser::ast::{ObjectName, TableFactor, TableWithJoins};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MssqlDmlTargetInFrom {
    AliasTable(Option<String>, String),
    AliasUnresolvable,
    SameTable,
    NotBound,
}

impl MssqlDmlTargetInFrom {
    pub(crate) fn is_bound(&self) -> bool {
        !matches!(self, MssqlDmlTargetInFrom::NotBound)
    }
}

pub(crate) fn canonicalize_mssql_table_parts(mut parts: Vec<String>) -> Vec<String> {
    match parts.as_mut_slice() {
        [] => parts,
        [table] => vec!["dbo".to_owned(), std::mem::take(table)],
        [.., schema, _] => {
            if schema.is_empty() {
                *schema = "dbo".to_owned();
            }
            parts
        }
    }
}

pub(crate) fn mssql_object_name_parts(name: &ObjectName) -> Option<Vec<String>> {
    let mut parts = Vec::with_capacity(name.0.len());
    for part in &name.0 {
        let ident = part.as_ident()?;
        parts.push(ident.value.to_ascii_lowercase());
    }
    if parts.is_empty() { None } else { Some(parts) }
}

pub(crate) fn resolve_mssql_update_target_in_from(
    target: &TableWithJoins,
    from_tables: &[TableWithJoins],
    is_cte: &impl Fn(&str) -> bool,
) -> MssqlDmlTargetInFrom {
    if !target.joins.is_empty() {
        return MssqlDmlTargetInFrom::NotBound;
    }
    let TableFactor::Table {
        name,
        alias: None,
        args: None,
        ..
    } = &target.relation
    else {
        return MssqlDmlTargetInFrom::NotBound;
    };
    resolve_mssql_dml_target_in_from(name, from_tables, is_cte)
}

pub(crate) fn resolve_mssql_dml_target_in_from(
    target_name: &ObjectName,
    from_tables: &[TableWithJoins],
    is_cte: &impl Fn(&str) -> bool,
) -> MssqlDmlTargetInFrom {
    let Some(raw_target) = mssql_object_name_parts(target_name) else {
        return MssqlDmlTargetInFrom::NotBound;
    };
    let target_is_single = raw_target.len() == 1;
    let target_is_cte = target_is_single && is_cte(&raw_target[0]);
    if target_is_single
        && let Some(alias_match) = find_alias_in_from(&raw_target[0], from_tables, is_cte)
    {
        return alias_match;
    }
    let target_key = canonicalize_mssql_table_parts(raw_target);
    if from_has_same_table(&target_key, target_is_cte, from_tables, is_cte) {
        MssqlDmlTargetInFrom::SameTable
    } else {
        MssqlDmlTargetInFrom::NotBound
    }
}

fn find_alias_in_from(
    target_alias: &str,
    from_tables: &[TableWithJoins],
    is_cte: &impl Fn(&str) -> bool,
) -> Option<MssqlDmlTargetInFrom> {
    from_tables
        .iter()
        .find_map(|twj| find_alias_in_twj(target_alias, twj, is_cte))
}

fn find_alias_in_twj(
    target_alias: &str,
    twj: &TableWithJoins,
    is_cte: &impl Fn(&str) -> bool,
) -> Option<MssqlDmlTargetInFrom> {
    find_alias_in_factor(target_alias, &twj.relation, is_cte).or_else(|| {
        twj.joins
            .iter()
            .find_map(|join| find_alias_in_factor(target_alias, &join.relation, is_cte))
    })
}

fn find_alias_in_factor(
    target_alias: &str,
    factor: &TableFactor,
    is_cte: &impl Fn(&str) -> bool,
) -> Option<MssqlDmlTargetInFrom> {
    match factor {
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => find_alias_in_twj(target_alias, table_with_joins, is_cte),
        TableFactor::Table {
            name,
            alias: Some(alias),
            args,
            ..
        } if alias.name.value.eq_ignore_ascii_case(target_alias) => {
            if args.is_some() {
                return Some(MssqlDmlTargetInFrom::AliasUnresolvable);
            }
            let Some(raw_from) = mssql_object_name_parts(name) else {
                return Some(MssqlDmlTargetInFrom::AliasUnresolvable);
            };
            if raw_from.len() == 1 && is_cte(&raw_from[0]) {
                return Some(MssqlDmlTargetInFrom::AliasUnresolvable);
            }
            match split_mssql_parts(raw_from) {
                Some((schema, table)) => Some(MssqlDmlTargetInFrom::AliasTable(schema, table)),
                None => Some(MssqlDmlTargetInFrom::AliasUnresolvable),
            }
        }
        _ => None,
    }
}

fn split_mssql_parts(mut parts: Vec<String>) -> Option<(Option<String>, String)> {
    let table = parts.pop()?;
    let schema = parts.pop().filter(|s| !s.is_empty());
    Some((schema, table))
}

fn from_has_same_table(
    target_key: &[String],
    target_is_cte: bool,
    from_tables: &[TableWithJoins],
    is_cte: &impl Fn(&str) -> bool,
) -> bool {
    from_tables
        .iter()
        .any(|twj| twj_has_same_table(target_key, target_is_cte, twj, is_cte))
}

fn twj_has_same_table(
    target_key: &[String],
    target_is_cte: bool,
    twj: &TableWithJoins,
    is_cte: &impl Fn(&str) -> bool,
) -> bool {
    factor_has_same_table(target_key, target_is_cte, &twj.relation, is_cte)
        || twj
            .joins
            .iter()
            .any(|join| factor_has_same_table(target_key, target_is_cte, &join.relation, is_cte))
}

fn factor_has_same_table(
    target_key: &[String],
    target_is_cte: bool,
    factor: &TableFactor,
    is_cte: &impl Fn(&str) -> bool,
) -> bool {
    match factor {
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => twj_has_same_table(target_key, target_is_cte, table_with_joins, is_cte),
        TableFactor::Table {
            name, args: None, ..
        } => {
            let Some(raw_from) = mssql_object_name_parts(name) else {
                return false;
            };
            let from_is_cte = raw_from.len() == 1 && is_cte(&raw_from[0]);
            target_is_cte == from_is_cte
                && canonicalize_mssql_table_parts(raw_from).as_slice() == target_key
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::canonicalize_mssql_table_parts;

    fn owned(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn canonicalizes_one_through_four_part_mssql_table_names() {
        assert_eq!(
            canonicalize_mssql_table_parts(owned(&["orders"])),
            owned(&["dbo", "orders"])
        );
        assert_eq!(
            canonicalize_mssql_table_parts(owned(&["dbo", "orders"])),
            owned(&["dbo", "orders"])
        );
        assert_eq!(
            canonicalize_mssql_table_parts(owned(&["stagingdb", "dbo", "orders"])),
            owned(&["stagingdb", "dbo", "orders"])
        );
        assert_eq!(
            canonicalize_mssql_table_parts(owned(&["stagingdb", "", "orders"])),
            owned(&["stagingdb", "dbo", "orders"])
        );
        assert_eq!(
            canonicalize_mssql_table_parts(owned(&["srv", "stagingdb", "dbo", "orders"])),
            owned(&["srv", "stagingdb", "dbo", "orders"])
        );
        assert_eq!(
            canonicalize_mssql_table_parts(owned(&["srv", "stagingdb", "", "orders"])),
            owned(&["srv", "stagingdb", "dbo", "orders"])
        );
    }
}

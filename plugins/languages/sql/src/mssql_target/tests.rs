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

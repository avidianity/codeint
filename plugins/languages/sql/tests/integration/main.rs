mod conformance;
mod hazards;
mod schema_rules;

pub(crate) fn mssql_shadowing_cte_update_case1(cte: &str) -> String {
    format!(
        "\
WITH {cte} AS (
    SELECT Id FROM dbo.Audit WHERE Id = 1
)
UPDATE dbo.Orders
SET GhostField = N'done'
FROM {cte} AS c
WHERE dbo.Orders.Notes = N'urgent'
   OR dbo.Orders.Status = 42
   OR dbo.Orders.MissingCol = 1
   OR EXISTS (SELECT 1 FROM dbo.Customers AS cust WHERE cust.Id = dbo.Orders.CustomerId);
"
    )
}

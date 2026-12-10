mod conformance;
mod hazards;
mod schema_rules;

pub(crate) fn mssql_orders_schema() -> &'static str {
    "\
CREATE TABLE [dbo].[Audit] ([Id] INT PRIMARY KEY, [OrderId] INT NOT NULL)
CREATE TABLE [dbo].[Customers] ([Id] INT PRIMARY KEY, [Region] NVARCHAR(32) NOT NULL)
CREATE TABLE [dbo].[Orders] (
    [Id] INT PRIMARY KEY,
    [CustomerId] INT NOT NULL,
    [Status] NVARCHAR(32) NOT NULL,
    [Notes] NVARCHAR(64)
)
CREATE TABLE [dbo].[OrdersArchive] ([Id] INT PRIMARY KEY, [Status] NVARCHAR(32) NOT NULL)
CREATE INDEX [IX_Orders_Status] ON [dbo].[Orders] ([Status])
"
}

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

pub(crate) fn mssql_tvf_update_sql(nested: bool) -> &'static str {
    if nested {
        "\
UPDATE Orders
SET CteOnly = 2
FROM (dbo.GetOrderDrafts(1) AS Orders INNER JOIN dbo.Audit AS a ON a.Id = Orders.Id)
WHERE Orders.CteOnly = 1
  AND EXISTS (SELECT 1 FROM dbo.Orders AS live WHERE live.Id = Orders.Id);
"
    } else {
        "\
UPDATE Orders
SET CteOnly = 2
FROM dbo.GetOrderDrafts(1) AS Orders
WHERE Orders.CteOnly = 1
  AND EXISTS (SELECT 1 FROM dbo.Orders AS live WHERE live.Id = Orders.Id);
"
    }
}

pub(crate) fn mssql_cross_db_update_sql(source_table: &str) -> String {
    format!(
        "\
UPDATE dbo.Orders
SET GhostField = N'done'
FROM {source_table} AS src
WHERE dbo.Orders.Id = src.Id
  AND (dbo.Orders.Notes = N'urgent'
    OR dbo.Orders.Status = 42
    OR dbo.Orders.MissingCol = 1
    OR EXISTS (SELECT 1 FROM dbo.Customers AS cust WHERE cust.Id = dbo.Orders.CustomerId));
"
    )
}

pub(crate) fn mssql_delete_target_from_audit_sql() -> &'static str {
    "\
DELETE dbo.Orders
FROM dbo.Audit AS a
WHERE dbo.Orders.Id = a.OrderId
  AND (dbo.Orders.Notes = N'urgent'
    OR dbo.Orders.Status = 42
    OR dbo.Orders.MissingCol = 1
    OR EXISTS (SELECT 1 FROM dbo.Orders AS o2 WHERE o2.CustomerId = dbo.Orders.CustomerId));
"
}

pub(crate) fn mssql_delete_shadowing_cte_source_sql(cte: &str) -> String {
    format!(
        "\
WITH {cte} AS (
    SELECT Id FROM dbo.Audit WHERE Id = 1
)
DELETE dbo.Orders
FROM {cte} AS c
WHERE dbo.Orders.Id = c.Id
  AND dbo.Orders.Status = 42
  AND EXISTS (SELECT 1 FROM dbo.Customers AS cust WHERE cust.Id = dbo.Orders.CustomerId);
"
    )
}

pub(crate) fn mssql_delete_tvf_alias_sql() -> &'static str {
    "\
DELETE Orders
FROM dbo.GetOrderDrafts(1) AS Orders
WHERE Orders.CteOnly = 1
  AND EXISTS (SELECT 1 FROM dbo.Orders AS live WHERE live.Id = Orders.Id);
"
}

pub(crate) fn mssql_delete_cross_db_sql(source_table: &str) -> String {
    format!(
        "\
DELETE dbo.Orders
FROM {source_table} AS src
WHERE dbo.Orders.Id = src.Id
  AND dbo.Orders.Status = 42;
"
    )
}

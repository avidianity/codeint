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

pub(crate) fn mssql_openjson_shadow_with_sql() -> &'static str {
    "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM OPENJSON(N'[1]') WITH (Val INT '$') AS o
    WHERE o.Val = 1
);
"
}

pub(crate) fn mssql_openjson_shadow_default_sql() -> &'static str {
    "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM OPENJSON(N'[\"a\"]') AS o
    WHERE o.[value] = N'a'
);
"
}

pub(crate) fn mssql_openjson_subquery_sql() -> &'static str {
    "\
SELECT j.[value]
FROM OPENJSON((
    SELECT *
    FROM dbo.Orders
    WHERE Notes = N'urgent'
       OR Status = 42
       OR MissingCol = 1
       OR Id = 1 OR Id = 2 OR Id = 3
)) AS j
WHERE EXISTS (SELECT 1 FROM dbo.Orders AS o2 WHERE o2.Id = 1);
"
}

pub(crate) fn mssql_pivot_shadow_sql() -> &'static str {
    "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM (SELECT OrderId, Id FROM dbo.Audit WHERE Id = 1) AS src
    PIVOT (COUNT(Id) FOR OrderId IN ([1], [2])) AS o
    WHERE o.[1] > 0
);
"
}

pub(crate) fn mssql_unpivot_shadow_sql() -> &'static str {
    "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM (SELECT Id, OrderId FROM dbo.Audit WHERE Id = 1) AS src
    UNPIVOT (Val FOR ColName IN (Id, OrderId)) AS o
    WHERE o.Val > 0
);
"
}

pub(crate) fn mssql_pivot_full_sql() -> &'static str {
    "\
SELECT p.CustomerId, p.[Open]
FROM (
    SELECT *
    FROM dbo.Orders
    WHERE Notes = N'urgent'
       OR Status = 42
       OR MissingCol = 1
       OR Id = 1 OR Id = 2 OR Id = 3
) AS src
PIVOT (COUNT(Id) FOR Status IN ([Open], [Closed])) AS p
WHERE EXISTS (
    SELECT 1
    FROM dbo.Orders AS o2
    WHERE o2.Id = p.CustomerId
);
"
}

pub(crate) fn mssql_unpivot_full_sql() -> &'static str {
    "\
SELECT u.Id, u.Val
FROM (
    SELECT *
    FROM dbo.Orders
    WHERE Notes = N'urgent'
       OR Status = 42
       OR MissingCol = 1
       OR Id = 1 OR Id = 2 OR Id = 3
) AS src
UNPIVOT (Val FOR ColName IN (Status, Notes)) AS u
WHERE EXISTS (
    SELECT 1
    FROM dbo.Orders AS o2
    WHERE o2.Id = u.Id
);
"
}

pub(crate) fn duckdb_pivot_invariance_sql() -> &'static str {
    "\
SELECT p.customer_id
FROM (
    SELECT *
    FROM orders
    WHERE notes = 'urgent'
       OR status = 42
       OR missing_col = 1
       OR id = 1 OR id = 2 OR id = 3
) AS src
PIVOT (COUNT(id) FOR status IN ('open', 'closed')) AS p
WHERE EXISTS (
    SELECT 1
    FROM orders AS o2
    WHERE o2.id = p.customer_id
);
"
}

pub(crate) fn duckdb_pivot_shadow_sql() -> &'static str {
    "\
SELECT o.id
FROM orders AS o
WHERE EXISTS (
    SELECT 1
    FROM (SELECT order_id, id FROM audit WHERE id = 1) AS src
    PIVOT (COUNT(id) FOR order_id IN (1, 2)) AS o
    WHERE o.val > 0
);
"
}

pub(crate) const MSSQL_MERGE_INSERT_SUBQUERY_SQL: &str = "\
MERGE dbo.Orders AS t
USING dbo.Audit AS s
ON t.Id = s.Id
WHEN NOT MATCHED THEN
    INSERT (GhostTargetCol)
    VALUES ((
        SELECT *
        FROM dbo.Orders AS o2
        WHERE o2.Id = s.GhostVal
    ));
";

pub(crate) const MSSQL_TVF_SUBQUERY_SQL: &str = "\
SELECT f.Val
FROM dbo.GetItems((
    SELECT *
    FROM dbo.Orders
    WHERE Notes = N'urgent'
       OR Status = 42
       OR MissingCol = 1
       OR Id = 1 OR Id = 2 OR Id = 3
)) AS f
WHERE EXISTS (SELECT 1 FROM dbo.Orders AS o2 WHERE o2.Id = 1);
";

pub(crate) const MSSQL_TABLE_HINT_DIRECT_SQL: &str = "\
SELECT o.Id
FROM dbo.Orders (NOLOCK) AS o
WHERE o.Id = 1;
";

pub(crate) const MSSQL_TABLE_HINT_SUBQUERY_SQL: &str = "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Audit (NOLOCK) AS a
    WHERE a.Id = 1
);
";

pub(crate) const MSSQL_MERGE_BARE_HINTS_SELF_SQL: &str = "\
MERGE dbo.Orders (HOLDLOCK) AS t
USING dbo.Orders (NOLOCK) AS s
ON t.CustomerId = s.Id
WHEN MATCHED THEN
    UPDATE SET
        GhostTarget = s.GhostSrc;
";

pub(crate) const MSSQL_CROSS_APPLY_VALUES_SQL: &str = "\
SELECT o.Id, v.Val
FROM dbo.Orders AS o
CROSS APPLY (VALUES
    (o.GhostCol),
    (CASE WHEN o.Notes = 42 THEN N'a' ELSE N'b' END)
) AS v(Val)
WHERE o.Id = 1;
";

pub(crate) const MSSQL_MERGE_USING_VALUES_SUBQUERY_SQL: &str = "\
MERGE dbo.Orders AS t
USING (VALUES (1, (
    SELECT *
    FROM dbo.Orders
    WHERE Status = 42
       OR MissingCol = 1
       OR Id = 1 OR Id = 2 OR Id = 3
))) AS s(Id, Status)
ON t.Id = s.Id
WHEN MATCHED THEN
    UPDATE SET t.Status = s.Status;
";

pub(crate) const MSSQL_APPLY_SELECT_VALUES_SQL: &str = "\
SELECT o.Id, agg.MaxVal
FROM dbo.Orders AS o
CROSS APPLY (
    SELECT MAX(v.Val) AS MaxVal
    FROM (VALUES
        (o.GhostCol),
        (CASE WHEN o.Notes = 42 THEN 1 ELSE 0 END)
    ) AS v(Val)
) AS agg
WHERE o.Id = 1;
";

pub(crate) const MSSQL_SCALAR_SUBQUERY_VALUES_SQL: &str = "\
SELECT o.Id, (
    SELECT MAX(v.Val)
    FROM (VALUES
        (o.GhostCol),
        (CASE WHEN o.Notes = 42 THEN 1 ELSE 0 END)
    ) AS v(Val)
) AS MaxVal
FROM dbo.Orders AS o
WHERE o.Id = 1;
";

pub(crate) const MSSQL_EXISTS_VALUES_SQL: &str = "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM (VALUES
        (o.GhostCol),
        (CASE WHEN o.Notes = 42 THEN 1 ELSE 0 END)
    ) AS v(Val)
    WHERE v.Val = 1
);
";

pub(crate) const MSSQL_UNCORRELATED_VALUES_SQL: &str = "\
SELECT v.Val
FROM (VALUES (1), (2)) AS v(Val)
WHERE v.Val = 1;
";

pub(crate) const MSSQL_APPLY_NESTED_LEADING_SELECT_SQL: &str = "\
SELECT o.Id, d.x
FROM dbo.Orders AS o
CROSS APPLY (
    (SELECT o.GhostCol AS x) AS d
    INNER JOIN dbo.Audit AS a ON a.OrderId = d.x
)
WHERE o.Id = 1;
";

pub(crate) const MSSQL_APPLY_NESTED_LEADING_VALUES_SQL: &str = "\
SELECT o.Id, v.Val
FROM dbo.Orders AS o
CROSS APPLY (
    (VALUES (o.GhostCol)) AS v(Val)
    INNER JOIN dbo.Audit AS a ON a.OrderId = v.Val
)
WHERE o.Id = 1;
";

pub(crate) const MSSQL_APPLY_NESTED_JOINED_SELECT_SQL: &str = "\
SELECT o.Id, d.x
FROM dbo.Orders AS o
CROSS APPLY (
    dbo.Audit AS a
    INNER JOIN (SELECT o.GhostCol AS x) AS d ON d.x = a.OrderId
)
WHERE o.Id = 1;
";

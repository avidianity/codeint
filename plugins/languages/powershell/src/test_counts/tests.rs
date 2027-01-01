use super::count;

#[test]
fn handles_nested_describe_inmodulescope_and_named_test_parameter() {
    let src = "\
InModuleScope 'MyMod' {
    Describe 'Nested' {
        It -Name 'uses named scriptblock' -Test {
            Assert-VerifiableMock
            $true | Should -BeTrue
        }
        Describe 'Empty table group' -ForEach @() {
            It 'skipped by empty foreach' {
                1 | Should -Be 1
            }
        }
    }
}
";
    let counts = count("tests/Nested.Tests.ps1", src).expect("counts");
    assert_eq!(counts.cases, 1);
    assert_eq!(counts.assertions, 2);
}

#[test]
fn handles_skip_with_numeric_zero_as_active() {
    let src = "\
Describe 'NumericSwitch' {
    It 'runs when skip is 0' -Skip:0 {
        1 | Should -Be 1
    }
    It 'skips when skip is 1' -Skip:1 {
        1 | Should -Be 1
    }
}
";
    let counts = count("tests/Switch.Tests.ps1", src).expect("counts");
    assert_eq!(counts.cases, 1);
    assert_eq!(counts.assertions, 1);
}

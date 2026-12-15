& "$PSScriptRoot/fetch_suite_core.ps1" `
    -Name "yaml/yaml-test-suite (data-2022-01-17)" `
    -RepoUrl "https://github.com/yaml/yaml-test-suite.git" `
    -ZipUrl "https://github.com/yaml/yaml-test-suite/archive/refs/tags/data-2022-01-17.zip" `
    -TargetRelativeDir "crates/yaml/tests" `
    -SuiteDirName "yaml-test-suite" `
    -MarkerFile "tags" `
    -Branch "data-2022-01-17"

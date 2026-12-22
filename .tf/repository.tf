module "repo" {
  source = "git::https://github.com/chaotic-ground/terraform-github-chaotic-repository?ref=v1.0.1"

  name        = "ablint"
  description = "A linter for Amber that measures code complexity"
  required_checks = [
    "actionlint",
    "cargo-deny",
    "cargo-machete",
    "clippy",
    "msrv",
    "no-long-comments",
    "repository-only",
    "rumdl",
    "rustdoc",
    "rustfmt",
    "semantic-pull-request",
    "taplo",
    "test",
    "typos",
    "yamllint",
    "zizmor",
  ]
  github_actions = var.github_actions
}

import {
  id = "ablint"
  to = module.repo.github_repository.this
}
import {
  for_each = var.github_actions ? {} : { alerts = 0 }
  id       = "ablint"
  to       = module.repo.github_repository_vulnerability_alerts.this[each.value]
}

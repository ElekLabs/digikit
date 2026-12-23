export default {
  extends: ['@commitlint/config-conventional'],
  // Dependabot's generated bodies have lines over 100 characters; the PR title is still checked separately.
  ignores: [(message) => /^Signed-off-by: dependabot\[bot\] <support@github\.com>\r?$/m.test(message)],
  rules: {
    'type-enum': [2, 'always', ['feat', 'fix', 'perf', 'refactor', 'docs', 'test', 'build', 'ci', 'chore', 'revert']],
    'scope-empty': [0],
    'scope-case': [2, 'always', 'kebab-case'],
    'header-max-length': [2, 'always', 100],
    'subject-full-stop': [2, 'never', '.'],
  },
};

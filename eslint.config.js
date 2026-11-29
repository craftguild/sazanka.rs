import js from '@eslint/js';
import globals from 'globals';
export default [
  { ignores: ['node_modules/**', 'target/**', '.craftguild/**', '.generated/**'] },
  js.configs.recommended,
  { files: ['web/**'], languageOptions: { globals: globals.browser } },
  { files: ['scripts/**', '*.config.js'], languageOptions: { globals: globals.node } },
  { files: ['tests/ui/**'], languageOptions: { globals: { ...globals.node, ...globals.browser } } },
];

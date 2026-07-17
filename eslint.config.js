import js from '@eslint/js'
import tseslint from 'typescript-eslint'
import pluginVue from 'eslint-plugin-vue'
import vueTsEslintConfig from '@vue/eslint-config-typescript'

export default [
  js.configs.recommended,
  ...tseslint.configs.recommended,
  ...pluginVue.configs['flat/essential'],
  ...vueTsEslintConfig(),
  {
    ignores: [
      'dist/**',
      'node_modules/**',
      'src-tauri/**',
      '*.config.*',
    ],
  },
  {
    rules: {
      // Tauri apps use `invoke` which doesn't need defined-vs-used checks here.
      'no-unused-vars': 'off',
      '@typescript-eslint/no-unused-vars': ['warn', { argsIgnorePattern: '^_', varsIgnorePattern: '^_' }],
      'vue/multi-word-component-names': 'off',
      // The codebase uses `any` pervasively for invoke payloads; tighten to
      // 'error' once types are backfilled.
      '@typescript-eslint/no-explicit-any': 'warn',
      'no-empty': 'warn',
      'preserve-caught-error': 'warn',
    },
  },
]

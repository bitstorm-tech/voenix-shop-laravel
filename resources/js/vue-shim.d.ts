// The type-aware linter reads .ts files without the Vue compiler, so it needs a shape for .vue imports.
declare module '*.vue' {
    import type { Component } from 'vue';

    const component: Component;
    export default component;
}

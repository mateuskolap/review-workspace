// Lets the linter's type checker resolve `.vue` imports from `.ts` files; vue-tsc uses the real component types...
declare module '*.vue' {
    import type { DefineComponent } from 'vue';

    const component: DefineComponent;
    export default component;
}

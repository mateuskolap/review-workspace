/** The short name of a document of conventions: a skill's folder, a command's file, or the path of anything else. */
export function conventionName(path: string): string {
    return (
        path.match(/([^/]+)\/SKILL\.md$/)?.[1] ??
        path.match(/^\.claude\/commands\/(.+)\.md$/)?.[1].replaceAll('/', ':') ??
        path
    );
}

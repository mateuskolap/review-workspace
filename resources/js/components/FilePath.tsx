/** A path with its folder shown quieter than the file name the eye looks for. */
export default function FilePath({ path }: { path: string }) {
    const slash = path.lastIndexOf('/');

    return (
        <>
            <span className="text-fg-muted">{path.slice(0, slash + 1)}</span>
            <span className="text-fg">{path.slice(slash + 1)}</span>
        </>
    );
}

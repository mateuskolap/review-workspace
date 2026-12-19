export interface Repository {
    id: number;
    name: string;
    path: string;
    default_branch: string;
    settings: Record<string, unknown>;
    created_at: string;
    updated_at: string;
}

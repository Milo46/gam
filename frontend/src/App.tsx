import { QueryClient, QueryClientProvider, useQuery } from "@tanstack/react-query";
import "./App.css";

interface Catalog {
    repositories: string[];
}

interface ImageSummary {
    tag: string;
    total_size: number;
    layer_count: number;
}

function formatBytes(bytes: number): string {
    if (bytes === 0) return "0 B";
    const units = ["B", "KB", "MB", "GB", "TB"];
    const i = Math.floor(Math.log(bytes) / Math.log(1024));
    return `${(bytes / Math.pow(1024, i)).toFixed(1)} ${units[i]}`;
}

function fetchCatalog(): Promise<Catalog> {
    return fetch("/v2/_catalog").then((res) => {
        if (!res.ok) throw new Error(`Registry returned ${res.status}`);
        return res.json() as Promise<Catalog>;
    });
}

function fetchSummary(name: string): Promise<ImageSummary> {
    return fetch(`/v2/${name}/manifests/latest/summary`).then((res) => {
        if (!res.ok) throw new Error(`Registry returned ${res.status}`);
        return res.json() as Promise<ImageSummary>;
    });
}


function useCatalog() {
    return useQuery({
        queryKey: ["catalog"],
        queryFn: fetchCatalog,
    });
}

function useSummary(name: string) {
    return useQuery({
        queryKey: ["summary", name],
        queryFn: () => fetchSummary(name),
    });
}

function RepoRow({ name }: { name: string }) {
    const { data, isLoading } = useSummary(name);

    return (
        <li key={name}>
            <span>{name}</span>
            {isLoading ? (
                <span className="skeleton" />
            ) : data ? (
                <span> · {formatBytes(data.total_size)} · {data.layer_count} layers</span>
            ) : (
                <span>unknown</span>
            )}
        </li>
    );
}

function Spinner() {
    return <div className="spinner" />;
}

function ErrorMessage({ error, onRetry }: { error: Error; onRetry?: () => void }) {
    return (
        <div className="error-message">
            <p>Couldn't load repositories.</p>
            <div className="error-detail">{error.message}</div>
            {onRetry && <button onClick={onRetry}>Try again</button>}
        </div>
    );
}

function EmptyState({ registryUrl }: { registryUrl: string }) {
    return (
        <div className="empty-state">
            <p>No images pushed yet.</p>
            <p>Push your first image to get started:</p>
            <pre>
                <code>docker push {registryUrl}/my-image:latest</code>
            </pre>
        </div>
    );
}

function RepoList() {
    const { data, isLoading, error } = useCatalog();

    if (isLoading) return <Spinner />;
    if (error) return <ErrorMessage error={error as Error} />;

    const repos = data!.repositories;

    if (repos.length === 0) {
        return <EmptyState registryUrl={window.location.host} />;
    }

    return (
        <ul>
            {repos.map((name) => (
                <RepoRow key={name} name={name} />
            ))}
        </ul>
    );
}

const queryClient = new QueryClient();

function App() {
    return (
        <>
            <h1>GAM - Local Container Registry</h1>
            <QueryClientProvider client={queryClient}>
                <RepoList />
            </QueryClientProvider>
        </>
    );
}

export default App;

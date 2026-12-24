// Names that components for v1 import, given by what the v2 panel has. Only what is used ends up in your build.
import {
    Alert, Badge, Button as PanelButton, Dialog, Input as PanelInput, Label as PanelLabel, PageContentBlock as PanelPage,
    Spinner, bytesToString, http, httpErrorToHuman, toast, useCurrentServer, useCurrentServerPermissions, useCurrentUser, useSiteSettings,
} from '@pterodactyl/sdk';
import { createElement as h, forwardRef, useMemo, useState, useSyncExternalStore, type ReactNode } from 'react';

type Any = any;

// Data of the panel, in the shape v1 had

function serverData(server: Any) {
    const a = server?.attributes ?? server;
    if (!a) return undefined;
    const get = (camel: string) => a[camel] ?? a[camel.replace(/[A-Z]/g, (c) => `_${c.toLowerCase()}`)];
    const list = (name: string) => (a.relationships?.[name]?.data ?? a[name] ?? []).map((item: Any) => item.attributes ?? item);

    return {
        ...a,
        id: a.identifier ?? a.id,
        internalId: get('internalId'),
        sftpDetails: get('sftpDetails'),
        featureLimits: get('featureLimits'),
        eggFeatures: get('eggFeatures') ?? [],
        dockerImage: get('dockerImage'),
        isTransferring: get('isTransferring') ?? false,
        isNodeUnderMaintenance: get('isNodeUnderMaintenance') ?? false,
        allocations: list('allocations').map((one: Any) => ({ ...one, isDefault: one.is_default ?? one.isDefault })),
        variables: list('variables').map((one: Any) => ({ ...one, envVariable: one.env_variable, serverValue: one.server_value, defaultValue: one.default_value, isEditable: one.is_editable })),
    };
}

function useServerState() {
    const server = useCurrentServer() as Any;
    const permissions = useCurrentServerPermissions() as Any;

    return useMemo(() => ({ server: { data: serverData(server), permissions, inConflictState: false }, status: { value: null } }), [server, permissions]);
}

// The file manager of v2 reads its folder from the address, so there is nothing to tell it.
const serverActions = { files: { setDirectory: (_folder: string) => undefined } };
export const ServerContext = {
    useStoreState: <T,>(select: (state: Any) => T): T => select(useServerState()),
    useStoreActions: <T,>(select: (actions: Any) => T): T => select(serverActions),
};

// Messages: they show where FlashMessageRender stands, or as a toast when it stands nowhere.

type Flash = { key?: string; type: string; title?: string; message: string };
let flashes: Flash[] = [];
const listeners = new Set<() => void>();
const shown = new Set<string>();
const change = (next: Flash[]) => {
    flashes = next;
    listeners.forEach((tell) => tell());
};
const words = { error: 'danger', danger: 'danger', success: 'success', warning: 'warning' } as Any;
const addFlash = (flash: Flash) => {
    if (flash.key && shown.has(flash.key)) change([...flashes, flash]);
    else (flash.type === 'success' ? toast.success : flash.type === 'info' ? toast.info : toast.error)(flash.message);
};
const clearFlashes = (key?: string) => flashes.length > 0 && change(key ? flashes.filter((flash) => flash.key !== key) : []);
const addError = (error: Any) => addFlash({ type: 'error', ...(typeof error === 'string' ? { message: error } : error) });
const clearAndAddHttpError = ({ key, error }: { key?: string; error?: Any }) => {
    clearFlashes(key);
    if (error) addFlash({ key, type: 'error', message: httpErrorToHuman(error) });
};
const actions = { addFlash, addError, clearFlashes, clearAndAddHttpError };

export const useFlash = () => actions;
export const useFlashKey = (key: string) => ({
    addError: (message: string) => addError({ key, message }),
    clearFlashes: () => clearFlashes(key),
    clearAndAddHttpError: (error?: Any) => clearAndAddHttpError({ key, error }),
});

export function FlashMessageRender({ byKey, className }: { byKey?: string; className?: string }) {
    if (byKey) shown.add(byKey);
    const all = useSyncExternalStore((tell) => (listeners.add(tell), () => void listeners.delete(tell)), () => flashes);
    const mine = all.filter((flash) => !byKey || flash.key === byKey);

    return mine.length ? <div className={className}>{mine.map((flash, n) => <Alert key={n} type={words[flash.type] ?? 'info'}>{flash.message}</Alert>)}</div> : null;
}

export function useStoreState<T>(select: (state: Any) => T): T {
    const user = useCurrentUser() as Any;
    const settings = useSiteSettings() as Any;

    return select({ user: { data: user && { ...user, rootAdmin: user.rootAdmin ?? user.root_admin } }, settings: { data: settings }, flashes: { items: flashes }, progress: {} });
}
export const useStoreActions = <T,>(select: (state: Any) => T): T => select({ flashes: actions, user: {}, progress: {} });

// Elements whose properties changed

export const Button = forwardRef<HTMLButtonElement, Any>(({ size, variant, isSecondary, color, ...props }, ref) => (
    <PanelButton ref={ref} isSecondary={isSecondary || variant === 'secondary'} color={color === 'primary' || color === 'green' || color === 'red' || color === 'grey' ? color : undefined} size={size === 'xsmall' || size === 'small' || size === 'large' || size === 'xlarge' ? size : undefined} {...props} />
)) as Any;
Button.Text = forwardRef<HTMLButtonElement, Any>((props, ref) => <Button ref={ref} isSecondary {...props} />);
Button.Danger = forwardRef<HTMLButtonElement, Any>((props, ref) => <Button ref={ref} color='red' {...props} />);
Button.Sizes = { Small: 'xsmall', Default: 'small', Large: 'large' };
Button.Shapes = { Default: undefined, IconSquare: undefined };
Button.Variants = { Primary: undefined, Secondary: 'secondary' };
export const Options = { Size: Button.Sizes, Shape: Button.Shapes, Variant: Button.Variants };

// v1 told a page to draw its own messages with a key.
export const PageContentBlock = ({ showFlashKey, children, ...props }: Any) => <PanelPage {...props}>{showFlashKey && <FlashMessageRender byKey={showFlashKey} />}{children}</PanelPage>;
export const ServerContentBlock = ({ title, ...props }: Any) => {
    const name = (useCurrentServer() as Any)?.attributes?.name;

    return <PageContentBlock title={name ? `${name} | ${title}` : title} {...props} />;
};
export const Input = forwardRef<HTMLInputElement, Any>(({ hasError, isLight, ...props }, ref) => <PanelInput ref={ref} aria-invalid={hasError || undefined} {...props} />);
export const Textarea = forwardRef<HTMLTextAreaElement, Any>(({ hasError, isLight, className = '', ...props }, ref) => <textarea ref={ref} aria-invalid={hasError || undefined} className={`w-full rounded-md border border-input bg-background p-3 text-foreground ${className}`} {...props} />);
export const Select = forwardRef<HTMLSelectElement, Any>(({ hideDropdownArrow, className = '', ...props }, ref) => <select ref={ref} className={`w-full rounded-md border border-input bg-background p-3 text-foreground ${className}`} {...props} />);
export const Label = ({ isLight, ...props }: Any) => <PanelLabel {...props} />;
export const GreyRowBox = ({ $hoverable, className = '', ...props }: Any) => <div className={`flex items-center rounded-md border border-border bg-card p-4 text-card-foreground ${className}`} {...props} />;
export const SpinnerOverlay = ({ visible, children }: { visible: boolean; children?: ReactNode }) => (visible ? <div className='absolute inset-0 z-10 flex flex-col items-center justify-center bg-background/60'><Spinner />{children}</div> : null);

// @blueprint/ui

export const UiAlert = ({ type, className, children }: { type: 'warning' | 'danger' | 'info'; className?: string; children?: ReactNode }) => <Alert type={type} className={className}>{children}</Alert>;
export const UiBadge = ({ className = '', ...props }: Any) => <Badge size='sm' className={`ml-2 uppercase ${className}`} {...props} />;
export const UiDivider = ({ className = '', children }: { className?: string; children?: ReactNode }) => (children ? (
    <div className={`flex w-full items-center gap-2 text-sm text-muted-foreground ${className}`}>
        <span className='h-px grow bg-border' />
        <span>{children}</span>
        <span className='h-px grow bg-border' />
    </div>
) : <div className={`h-px w-full bg-border ${className}`} />);

// Files of a server

export const getFileContents = (uuid: string, file: string): Promise<string> => http.get(`/api/client/servers/${uuid}/files/contents`, { params: { file }, transformResponse: (text: Any) => text, responseType: 'text' }).then((answer: Any) => answer.data);
export const saveFileContents = (uuid: string, file: string, content: string): Promise<void> => http.post(`/api/client/servers/${uuid}/files/write`, content, { params: { file }, headers: { 'Content-Type': 'text/plain' } }).then(() => undefined);

export function FileNameModal({ visible, onDismissed, onFileNamed }: { visible: boolean; onDismissed: () => void; onFileNamed: (name: string) => void }) {
    const [name, setName] = useState('');

    return (
        <Dialog open={visible} onClose={onDismissed} title='File name'>
            <form onSubmit={(event) => {
                event.preventDefault();
                if (name.trim()) onFileNamed(join(hashToPath(location.hash), name.trim()));
            }}>
                <PanelInput aria-label='File name' autoFocus value={name} onChange={(event: Any) => setName(event.target.value)} />
                <div className='mt-4 flex justify-end'><PanelButton type='submit' disabled={!name.trim()}>Create file</PanelButton></div>
            </form>
        </Dialog>
    );
}

export const modes: { name: string; mime: string; ext: string[] }[] = [
    ['C', 'text/x-csrc', 'c h'], ['C++', 'text/x-c++src', 'cpp hpp cc'], ['C#', 'text/x-csharp', 'cs'], ['CSS', 'text/css', 'css'], ['Diff', 'text/x-diff', 'diff patch'],
    ['Dockerfile', 'text/x-dockerfile', 'dockerfile'], ['Go', 'text/x-go', 'go'], ['HTML', 'text/html', 'html htm'], ['Java', 'text/x-java', 'java'], ['JavaScript', 'text/javascript', 'js mjs cjs'],
    ['JSON', 'application/json', 'json'], ['Lua', 'text/x-lua', 'lua'], ['Markdown', 'text/x-markdown', 'md'], ['Nginx', 'text/x-nginx-conf', 'conf'], ['PHP', 'text/x-php', 'php'],
    ['Plain Text', 'text/plain', 'txt log'], ['Properties', 'text/x-properties', 'properties ini cfg'], ['Python', 'text/x-python', 'py'], ['Ruby', 'text/x-ruby', 'rb'], ['Rust', 'text/x-rustsrc', 'rs'],
    ['Shell', 'text/x-sh', 'sh bash'], ['SQL', 'text/x-sql', 'sql'], ['TOML', 'text/x-toml', 'toml'], ['TypeScript', 'application/typescript', 'ts tsx'], ['Vue', 'script/x-vue', 'vue'],
    ['XML', 'application/xml', 'xml'], ['YAML', 'text/x-yaml', 'yml yaml'],
].map(([name, mime, ext]) => ({ name, mime, ext: ext.split(' ') }));

// The few functions of node's path that components use

export const join = (...parts: string[]) => {
    const out: string[] = [];
    for (const part of parts.join('/').split('/')) {
        if (part === '..') out.pop();
        else if (part && part !== '.') out.push(part);
    }

    return (parts[0]?.startsWith('/') ? '/' : '') + out.join('/') || '.';
};
export const dirname = (path: string) => (path.includes('/') ? path.replace(/\/+$/, '').replace(/\/[^/]*$/, '') || '/' : '.');
export const basename = (path: string, ending = '') => {
    const name = path.replace(/\/+$/, '').split('/').pop() ?? '';

    return ending && name.endsWith(ending) ? name.slice(0, -ending.length) : name;
};
export const extname = (path: string) => basename(path).match(/.(\.[^.]*)$/)?.[1] ?? '';

// Addresses

const go = (to: Any, replace = false) => {
    const address = typeof to === 'string' ? to : `${to.pathname ?? location.pathname}${to.search ?? ''}${to.hash ?? ''}`;
    history[replace ? 'replaceState' : 'pushState']({}, '', address);
    dispatchEvent(new PopStateEvent('popstate'));
};
const moved = (tell: () => void) => {
    addEventListener('popstate', tell);

    return () => removeEventListener('popstate', tell);
};
export const useLocation = () => {
    const address = useSyncExternalStore(moved, () => location.href);

    return useMemo(() => {
        const { pathname, search, hash } = new URL(address);

        return { pathname, search, hash, state: undefined };
    }, [address]);
};
export const useHistory = () => useMemo(() => ({ push: (to: Any) => go(to), replace: (to: Any) => go(to, true), goBack: () => history.back(), location }), []);
export const useNavigate = () => (to: Any, options?: { replace?: boolean }) => go(to, options?.replace);
export function useParams<T = Record<string, string>>(): T {
    const { pathname } = useLocation();

    return { id: pathname.match(/^\/server\/([^/]+)/)?.[1], action: pathname.match(/\/files\/(edit|new)/)?.[1] } as T;
}
export const useRouteMatch = () => {
    const { pathname } = useLocation();

    return { url: pathname, path: pathname, params: useParams() };
};
export const Link = ({ to, onClick, activeClassName, exact, ...props }: Any) => {
    const address = typeof to === 'string' ? to : `${to.pathname}${to.search ?? ''}${to.hash ?? ''}`;

    return <a href={address} onClick={(event) => {
        onClick?.(event);
        if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || props.target) return;
        event.preventDefault();
        go(address);
    }} {...props} />;
};
export const NavLink = Link;

// Helpers

export { bytesToString };
export const encodePathSegments = (path: string) => path.split('/').map(encodeURIComponent).join('/');
export const hashToPath = (hash: string) => (hash.length > 0 ? decodeURIComponent(hash.substring(1)) : '/');
export const randomInt = (low: number, high: number) => Math.floor(Math.random() * (high - low) + low);

// twin.macro: tw`...` becomes a list of classes, tw.div`...` an element with them

const classList = (text: TemplateStringsArray, ...values: Any[]) => String.raw({ raw: text.raw }, ...values.map((value) => value ?? '')).replace(/\s+/g, ' ').trim();
const element = (tag: Any) => (text: TemplateStringsArray, ...values: Any[]) => {
    const classes = classList(text, ...values);

    return forwardRef<Any, Any>(({ className = '', ...props }, ref) => h(tag, { ref, className: `${classes} ${className}`.trim(), ...props }));
};
export const tw: Any = new Proxy(classList as Any, {
    apply: (_target, _self, [first, ...rest]) => (Array.isArray(first) ? classList(first as Any, ...rest) : element(first)),
    get: (target, tag) => (typeof tag === 'string' && !(tag in Function.prototype) ? element(tag) : target[tag]),
});
export const theme = (name: string) => `var(--${name.replace(/`/g, '').replaceAll('.', '-').replace(/^colors-/, 'color-')})`;

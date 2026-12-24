import { ProgressBar, bytesToString, cn } from '@pterodactyl/sdk';
import { Slot, type ServerStatMetric, type ViewProps } from '@pterodactyl/sdk/theme';

function Usage({ label, text, metric }: { label: string; text: string; metric: ServerStatMetric }) {
    // A limit of 0 means no limit, so there is nothing to fill.
    const full = metric.limit > 0 ? Math.min((metric.value / metric.limit) * 100, 100) : null;

    return (
        <div className='min-w-0 space-y-1.5 text-xs'>
            <p className='text-muted-foreground'>{label}</p>
            <p className='truncate'>{text}</p>
            {full !== null && <ProgressBar value={full} label={label} tone={metric.alarm ?? 'accent'} />}
        </div>
    );
}

export default function ServerCard({ model, server, className }: ViewProps<'dashboard.serverCard'>) {
    const { state } = model;
    const word = state.kind === 'ready' ? state.power : state.kind === 'unavailable' ? state.reason.replace('-', ' ') : 'checking';

    return (
        <div className={cn('space-y-4', className)}>
            <div className='flex items-start gap-3'>
                <div className='min-w-0 flex-1'>
                    <p className='truncate text-lg font-semibold'>{model.name}</p>
                    <p className='truncate font-mono text-xs text-muted-foreground'>{model.address ?? 'No address'}</p>
                </div>
                <Slot name='dashboard.serverRow.name.after' data={server} />
                <span className='flex shrink-0 items-center gap-2 text-xs text-muted-foreground'>
                    <span className={cn('size-2 rounded-full', word === 'running' ? 'bg-success' : word === 'offline' ? 'bg-destructive' : 'bg-warning')} />
                    {word}
                </span>
            </div>
            {state.kind === 'ready' && (
                <div className='grid grid-cols-3 gap-4'>
                    <Usage label='CPU' text={`${state.cpu.value.toFixed(0)}%`} metric={state.cpu} />
                    <Usage label='Memory' text={bytesToString(state.memory.value)} metric={state.memory} />
                    <Usage label='Disk' text={bytesToString(state.disk.value)} metric={state.disk} />
                </div>
            )}
        </div>
    );
}

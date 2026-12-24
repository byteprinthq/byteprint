import { bytesToString, cn } from '@pterodactyl/sdk';
import type { ServerStatMetric, ViewProps } from '@pterodactyl/sdk/theme';

function Number({ label, text, metric, unit }: { label: string; text: string; metric?: ServerStatMetric; unit?: (value: number) => string }) {
    const tone = metric?.alarm === 'danger' ? 'text-destructive' : metric?.alarm === 'warning' ? 'text-warning' : '';

    return (
        <div className='min-w-0'>
            <p className='text-xs text-muted-foreground'>{label}</p>
            <p className={cn('truncate text-lg font-semibold', tone)}>
                {text}
                {metric && unit && metric.limit > 0 && <span className='text-xs font-normal text-muted-foreground'> of {unit(metric.limit)}</span>}
            </p>
        </div>
    );
}

const percent = (value: number) => `${value.toFixed(0)}%`;

/** One quiet row of numbers. They change while the server runs. */
export default function ServerNumbers({ model, className }: ViewProps<'server.stats'>) {
    return (
        <div className={cn('grid grid-cols-2 gap-4 rounded-xl border border-border bg-card p-4 md:grid-cols-5', className)}>
            <Number label='State' text={model.state ?? 'checking'} />
            <Number label='Address' text={model.address ?? 'None'} />
            <Number label='CPU' text={percent(model.cpu.value)} metric={model.cpu} unit={percent} />
            <Number label='Memory' text={bytesToString(model.memory.value)} metric={model.memory} unit={bytesToString} />
            <Number label='Disk' text={bytesToString(model.disk.value)} metric={model.disk} unit={bytesToString} />
        </div>
    );
}

import { Play, RotateCcw, Square } from 'lucide-react';
import { Button, PanelLink, Spinner, Switch } from '@pterodactyl/sdk';
import { Slot, View, type ServerListItem, type ViewProps } from '@pterodactyl/sdk/theme';

/** Shows only what this person may do, and only what makes sense right now. */
function Power({ item }: { item: ServerListItem }) {
    const { state, permissions, actions, sending } = item;
    if (state.kind !== 'ready') return null;
    if (state.power === 'offline') {
        return permissions.start ? (
            <Button size='xsmall' color='green' disabled={sending} onClick={actions.start}>
                <Play className='size-3.5' aria-hidden /> Start
            </Button>
        ) : null;
    }

    return (
        <>
            {permissions.restart && (
                <Button size='xsmall' color='grey' disabled={sending} onClick={actions.restart}>
                    <RotateCcw className='size-3.5' aria-hidden /> Restart
                </Button>
            )}
            {permissions.stop && (
                <Button size='xsmall' color='red' disabled={sending} onClick={actions.stop}>
                    <Square className='size-3.5' aria-hidden /> Stop
                </Button>
            )}
        </>
    );
}

function Pages({ model }: ViewProps<'dashboard.serverList'>) {
    const { pagination, actions } = model;
    if (!pagination || pagination.totalPages < 2) return null;
    const { currentPage, totalPages } = pagination;

    return (
        <nav aria-label='Pages' className='mt-6 flex items-center justify-center gap-3 text-sm'>
            <Button size='xsmall' color='grey' disabled={currentPage === 1} onClick={() => actions.setPage(currentPage - 1)}>
                Previous
            </Button>
            {currentPage} of {totalPages}
            <Button size='xsmall' color='grey' disabled={currentPage === totalPages} onClick={() => actions.setPage(currentPage + 1)}>
                Next
            </Button>
        </nav>
    );
}

/** The servers as cards, with the power buttons on the card. */
export default function ServerGrid(props: ViewProps<'dashboard.serverList'>) {
    const { model } = props;
    const others = model.scope === 'others';

    return (
        <>
            <div className='mb-6 flex flex-wrap items-center justify-between gap-4'>
                <h1 className='text-2xl font-semibold'>Servers</h1>
                {model.canViewOthers && (
                    <Switch
                        checked={others}
                        onChange={() => model.actions.setScope(others ? 'mine' : 'others')}
                        label="Other people's servers"
                        controlPosition='end'
                    />
                )}
            </div>
            <Slot name='dashboard.before' />
            {model.loading && <Spinner size='large' centered />}
            {!model.loading && model.servers.length === 0 && (
                <p className='rounded-xl border border-border bg-card p-8 text-center text-muted-foreground'>There are no servers here yet.</p>
            )}
            <ul className='grid grid-cols-1 gap-4 sm:grid-cols-2 2xl:grid-cols-3'>
                {model.servers.map((item) => (
                    <li key={item.uuid} className='flex min-w-0 flex-col gap-4 rounded-xl border border-border bg-card p-5'>
                        <Slot name='dashboard.serverRow.before' data={item.server} />
                        <PanelLink destination={{ to: '/server/$id', params: { id: item.identifier } }} aria-label={item.name} className='text-foreground no-underline'>
                            <View name='dashboard.serverCard' server={item.server} />
                        </PanelLink>
                        <Slot name='dashboard.serverRow.metrics.after' data={item.server} />
                        <div className='mt-auto flex flex-wrap gap-2'>
                            <Power item={item} />
                        </div>
                        <Slot name='dashboard.serverRow.after' data={item.server} />
                    </li>
                ))}
            </ul>
            <Pages {...props} />
            <Slot name='dashboard.after' />
        </>
    );
}

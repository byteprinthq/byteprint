// The settings an extension registered with the panel, on its own page. Read and saved by the panel's own way.
import { createElement as h, useEffect, useId, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Input, Select, Spinner, Switch, TextArea, http, httpErrorToHuman, toast, useNavigationBlocker } from '@pterodactyl/sdk';
import { Open } from './ui.js';
import { t } from './words.js';

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
// A secret comes back covered; it is only sent when somebody writes a new one.
const stored = (field) => field.field === 'password' ? '' : field.value;
const sent = (field, value) => field.field === 'list' ? value.map((line) => line.trim()).filter(Boolean) : field.field === 'number' ? (value === '' ? '' : Number(value)) : value;

function Control({ field, value, onChange, id, about }) {
    const rest = { id, 'aria-describedby': about };
    const write = (event) => onChange(event.target.value);
    const options = field.options?.map((one) => ({ value: one.value, label: one.label }));
    if (field.field === 'select') return h(Select, { ...rest, value: value ?? null, options, onChange });
    if (field.field === 'multiselect') return h(Select, { ...rest, multiple: true, value: Array.isArray(value) ? value : [], options, onChange });
    if (field.field === 'textarea') return h(TextArea, { ...rest, rows: 3, dir: 'auto', value: value ?? '', maxLength: field.constraints?.max_length ?? undefined, onChange: write });
    if (field.field === 'list') return h(TextArea, { ...rest, rows: Math.min(8, Math.max(3, (value?.length ?? 0) + 1)), dir: 'ltr', value: (Array.isArray(value) ? value : []).join('\n'), onChange: (event) => onChange(event.target.value === '' ? [] : event.target.value.split('\n')) });
    if (field.field === 'file') return h(Open, { path: 'extensions' }, t('fileElsewhere'));

    return h(Input, { ...rest, type: { password: 'password', number: 'number', color: 'text' }[field.field] ?? 'text', step: 'any', dir: 'auto', autoComplete: field.field === 'password' ? 'new-password' : 'off', value: value ?? '', placeholder: field.field === 'password' && field.value ? t('secretStored') : undefined, onChange: write });
}

function Line({ field, value, onChange }) {
    const id = useId();
    const about = field.help ? `${id}-help` : undefined;
    const help = field.help && h('p', { id: about, className: 'byp-soft', dir: 'auto' }, field.help);
    if (field.field === 'toggle') return h('div', { className: 'byp-field byp-field-switch' }, h('div', {}, h('label', { htmlFor: id, dir: 'auto' }, field.label), help), h(Switch, { id, checked: value === true, 'aria-label': field.label, onChange }));

    return h('div', { className: 'byp-field' }, h('label', { htmlFor: id, dir: 'auto' }, field.label), h(Control, { field, value, onChange, id, about }), field.field === 'list' && h('p', { className: 'byp-soft' }, t('onePerLine')), help);
}

export default function Form({ id, name, focus }) {
    const address = `/api/admin/extensions/${id}/settings`;
    const query = useQuery({ queryKey: ['byteprint', 'form', id], queryFn: () => http.get(address).then((answer) => answer.data.data) });
    const [draft, setDraft] = useState({});
    const [saving, setSaving] = useState(false);
    const [error, setError] = useState(null);
    const fields = query.data?.schema ?? [];
    const changed = Object.keys(draft).length;
    useNavigationBlocker(changed > 0, { message: t('leave') });
    useEffect(() => {
        if (focus && query.data) document.getElementById('byp-settings')?.scrollIntoView({ block: 'start' });
    }, [focus, !!query.data]);
    if (query.isPending) return h(Spinner, { centered: true });
    if (query.error) return h('p', { className: 'byp-soft', role: 'alert' }, httpErrorToHuman(query.error));

    const put = (field) => (value) => setDraft(({ [field.input]: _, ...others }) => same(value, stored(field)) ? others : { ...others, [field.input]: value });
    const save = async (event) => {
        event.preventDefault();
        setSaving(true);
        setError(null);
        try {
            const settings = {};
            for (const field of fields) {
                const value = sent(field, field.input in draft ? draft[field.input] : stored(field));
                if (field.field === 'file' || (field.field === 'password' && value === '')) continue;
                settings[field.input] = value;
            }
            await http.patch(address, { settings });
            await query.refetch();
            setDraft({});
            toast.success(t('settingsSaved', { name }));
        } catch (problem) {
            setError(httpErrorToHuman(problem));
        }
        setSaving(false);
    };
    const parts = [...new Set(fields.map((field) => field.tab ?? ''))];
    const fold = fields.length > 8 && parts.length > 1 && !parts.includes('');

    return h('form', { className: 'byp-form', onSubmit: save },
        // A long form shows its first part; the others open with one press.
        parts.map((part, n) => h(fold ? 'details' : 'div', { key: part, className: 'byp-form-part', open: fold ? n === 0 : undefined, role: fold ? undefined : 'group', 'aria-label': fold ? undefined : part || name }, part && h(fold ? 'summary' : 'h3', { dir: 'auto' }, part),
            fields.filter((field) => (field.tab ?? '') === part).map((field) => h(Line, { key: field.input, field, value: field.input in draft ? draft[field.input] : stored(field), onChange: put(field) })))),
        error && h('p', { className: 'byp-wrong', role: 'alert' }, error),
        h('div', { className: 'byp-presses' }, h('button', { type: 'submit', className: 'byp-main', disabled: !changed || saving }, t('save')),
            changed > 0 && h('button', { type: 'button', className: 'byp-quiet', disabled: saving, onClick: () => { setDraft({}); setError(null); } }, t('discard'))));
}

// css={tw`...`} was a feature of the v1 build. Here it adds the classes, or the styles if it is an object.
import { Fragment, jsx as make, jsxs as makes } from 'react/jsx-runtime';

const words = (css: any): string => (Array.isArray(css) ? css.map(words).filter(Boolean).join(' ') : typeof css === 'string' ? css : '');
const change = (props: any) => {
    if (!props || !('css' in props)) return props;
    const { css, className, style, ...rest } = props;
    const styles = Object.assign({}, ...[css].flat().filter((one: any) => one && typeof one === 'object'));

    return { ...rest, className: [words(css), className].filter(Boolean).join(' ') || undefined, style: Object.keys(styles).length ? { ...styles, ...style } : style };
};

export { Fragment };
export const jsx = (type: any, props: any, key?: any) => make(type, change(props), key);
export const jsxs = (type: any, props: any, key?: any) => makes(type, change(props), key);

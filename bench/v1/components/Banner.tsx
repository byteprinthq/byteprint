import React from 'react';
import tw from 'twin.macro';
import { useStoreState } from 'easy-peasy';

const Box = tw.div`mb-4 rounded bg-neutral-700 p-4 text-neutral-200`;

export default () => {
    const name = useStoreState((state) => state.user.data!.username);

    return <Box><span css={tw`font-bold`}>Cats</span> say hello to {name}</Box>;
};

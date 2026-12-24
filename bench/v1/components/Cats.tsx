import React, { useEffect, useState } from 'react';
import http from '@/api/http';
import { ServerContext } from '@/state/server';
import ServerContentBlock from '@/components/elements/ServerContentBlock';
import TitledGreyBox from '@/components/elements/TitledGreyBox';
import { Button } from '@/components/elements/button/index';
import useFlash from '@/plugins/useFlash';

export default () => {
    const uuid = ServerContext.useStoreState((state) => state.server.data!.uuid);
    const { addFlash } = useFlash();
    const [cat, setCat] = useState('');
    useEffect(() => {
        http.get('/api/client/extensions/{identifier}/cat').then(({ data }) => setCat(data.name));
    }, []);

    return (
        <ServerContentBlock title={'Cats'} showFlashKey={'cats'}>
            <TitledGreyBox title={'Cat of this panel'}>
                <p className={'text-neutral-200'}>{cat} lives on {uuid}</p>
                <Button onClick={() => addFlash({ key: 'cats', type: 'success', message: 'Meow' })}>Pet</Button>
            </TitledGreyBox>
        </ServerContentBlock>
    );
};

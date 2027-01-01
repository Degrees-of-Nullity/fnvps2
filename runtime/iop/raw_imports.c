/* What raw.c takes from other modules. By itself, because the tables must stay in this order. */
#include <mcman.h>
#include <sifcmd.h>
#include <thbase.h>

xmcman_IMPORTS_start
I_McReadPage
xmcman_IMPORTS_end

sifcmd_IMPORTS_start
I_sceSifInitRpc
I_sceSifSetRpcQueue
I_sceSifRegisterRpc
I_sceSifRpcLoop
sifcmd_IMPORTS_end

thbase_IMPORTS_start
I_CreateThread
I_StartThread
I_GetThreadId
thbase_IMPORTS_end

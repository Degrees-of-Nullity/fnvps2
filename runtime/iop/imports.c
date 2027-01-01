/* What voices.c takes from other modules. By itself, because the tables must stay in this order. */
#include <libsd.h>
#include <sifcmd.h>
#include <thbase.h>

libsd_IMPORTS_start
I_sceSdInit
I_sceSdSetParam
I_sceSdSetSwitch
I_sceSdSetAddr
I_sceSdGetAddr
I_sceSdVoiceTrans
I_sceSdVoiceTransStatus
libsd_IMPORTS_end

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
